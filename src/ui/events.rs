use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::JsCast;
use web_sys::{
    Document, Element, Event, EventTarget, HtmlInputElement, KeyboardEvent, MouseEvent,
    PopStateEvent, Window,
};

use crate::config::{Difficulty, FaceConfig};
use crate::custom::quick_taunt_by_index;
use crate::game::GamePhase;
use crate::input::{poll_browser_gamepads, ControlBindings, GamepadBindings, PlayerKeyBindings};
use crate::maps::MapId;
use crate::nav::NavDir;

use super::dom::is_typing_target;
use super::state::{LabDraft, RebindTarget, View, WikiSection};
use super::App;

fn listen<E, F>(target: &EventTarget, event: &str, app: &Rc<RefCell<App>>, mut f: F)
where
    E: FromWasmAbi + 'static,
    F: FnMut(&mut App, E) + 'static,
{
    let app_ref = Rc::clone(app);
    let cb = Closure::<dyn FnMut(E)>::new(move |ev: E| {
        if let Ok(mut st) = app_ref.try_borrow_mut() {
            f(&mut st, ev);
        }
    });
    let _ = target.add_event_listener_with_callback(event, cb.as_ref().unchecked_ref());
    cb.forget();
}

impl App {
    pub(super) fn attach_listeners(
        app: &Rc<RefCell<Self>>,
        window: &Window,
        doc: &Document,
        root: &Element,
    ) {
        listen(doc, "click", app, |st, ev: MouseEvent| st.handle_click(&ev));
        // [CUSTOM FEATURE] Mouse side buttons (Mouse4 = Back, Mouse5 = Forward) + browser History API sync
        listen(window, "mousedown", app, |_st, ev: MouseEvent| {
            if NavDir::from_mouse_button(ev.button()).is_some() {
                ev.prevent_default();
            }
        });
        listen(window, "auxclick", app, |_st, ev: MouseEvent| {
            if NavDir::from_mouse_button(ev.button()).is_some() {
                ev.prevent_default();
            }
        });
        listen(window, "mouseup", app, |st, ev: MouseEvent| {
            if let Some(dir) = NavDir::from_mouse_button(ev.button()) {
                ev.prevent_default();
                ev.stop_propagation();
                st.pending_mouse_nav = Some((dir, st.popstate_seq, 2));
            }
        });
        listen(window, "popstate", app, |st, ev: PopStateEvent| {
            st.handle_popstate(&ev);
        });
        listen(root, "input", app, |st, ev: Event| st.handle_input(&ev));
        listen(root, "change", app, |st, ev: Event| st.handle_change(&ev));
        listen(root, "submit", app, |st, ev: Event| st.handle_submit(&ev));
        listen(window, "keydown", app, |st, ev: KeyboardEvent| st.handle_key_down(&ev));
        listen(window, "keyup", app, |st, ev: KeyboardEvent| {
            let code = ev.code();
            st.held_hotkeys.remove(&code);
            st.input.on_key_up(&code);
        });
        listen(window, "blur", app, |st, _ev: Event| {
            st.held_hotkeys.clear();
            st.input.clear();
        });
        listen(doc, "visibilitychange", app, |st, _ev: Event| {
            if st.doc.hidden() {
                st.held_hotkeys.clear();
                st.input.clear();
            }
        });
        // [CUSTOM FEATURE] Immediate refresh when any USB/Bluetooth controller connects or disconnects
        for event_name in ["gamepadconnected", "gamepaddisconnected"] {
            listen(window, event_name, app, |st, _ev: Event| {
                let snaps = poll_browser_gamepads(&st.window);
                let _ = st.input.poll_gamepads(&snaps);
                st.sync_pad_badge_dom();
                if st.view == View::Settings {
                    st.refresh_settings_controllers_dom();
                }
            });
        }
    }

    pub(super) fn commit_controls(&mut self, rerender: bool) {
        self.profile.save();
        self.input.set_bindings(self.profile.controls.clone());
        self.sound.play_ui_click();
        if rerender {
            self.render_all();
        }
    }

    fn toggle_rebind_target(&mut self, next: RebindTarget) {
        self.sound.play_ui_click();
        self.rebind_target = if self.rebind_target.as_ref() == Some(&next) {
            None
        } else {
            Some(next)
        };
        self.render_all();
    }

    fn handle_key_down(&mut self, ev: &KeyboardEvent) {
        let code = ev.code();
        let is_repeat = ev.repeat() || !self.held_hotkeys.insert(code.clone());

        // [CUSTOM FEATURE] Live hotkey rebind capture on the Settings screen
        if self.view == View::Settings {
            if let Some(target) = self.rebind_target.clone() {
                ev.prevent_default();
                if is_repeat {
                    return;
                }
                if code == "Escape" {
                    self.rebind_target = None;
                    self.sound.play_ui_click();
                    self.render_all();
                    return;
                }
                if let RebindTarget::Keyboard(slot) = target {
                    if self.profile.controls.set_key_binding(&slot, code) {
                        self.rebind_target = None;
                        self.commit_controls(true);
                    }
                }
                return;
            }
        }

        if self.view == View::InGame && self.inline_chat_open {
            if code == "Escape" {
                ev.prevent_default();
                if !is_repeat {
                    self.close_inline_chat();
                }
            }
            return;
        }

        if is_typing_target(ev) {
            return;
        }

        if code == self.profile.controls.mute && !ev.ctrl_key() && !ev.meta_key() && !ev.alt_key() {
            ev.prevent_default();
            if !is_repeat {
                self.toggle_sfx();
            }
            return;
        }

        if self.view != View::InGame && code == "Escape" && !ev.ctrl_key() && !ev.meta_key() && !ev.alt_key() {
            if self.view != View::Title {
                ev.prevent_default();
                if !is_repeat {
                    if self.nav_history.can_go_back() {
                        self.handle_mouse_nav(NavDir::Back);
                    } else {
                        self.sound.play_ui_click();
                        self.navigate_to(View::Title, None);
                    }
                }
            }
            return;
        }

        if self.view == View::InGame && (code == self.profile.controls.pause || code == "Escape") {
            ev.prevent_default();
            if !is_repeat {
                let finished = self
                    .active_match
                    .as_ref()
                    .is_some_and(|g| g.phase == GamePhase::Finished);
                if finished && code == "Escape" {
                    self.sound.play_ui_click();
                    self.exit_match_to_lobby();
                } else {
                    self.toggle_pause();
                }
            }
            return;
        }

        if self.view == View::InGame && code == self.profile.controls.chat {
            let is_paused = self.active_match.as_ref().map(|g| g.paused).unwrap_or(false);
            if !is_paused {
                ev.prevent_default();
                if !is_repeat {
                    self.open_inline_chat();
                }
            }
            return;
        }

        // [CUSTOM FEATURE] Customizable Quick-Taunt speech bubble hotkeys when not typing
        if self.view == View::InGame && !ev.ctrl_key() && !ev.meta_key() && !ev.alt_key() {
            if let Some(idx) = self.profile.controls.taunt_index_for_key(&code) {
                if let Some(taunt) = quick_taunt_by_index(idx) {
                    if let Some(ref mut g) = self.active_match {
                        if !g.paused && g.custom_rules.arcade_polish {
                            ev.prevent_default();
                            if !is_repeat {
                                g.say_as_primary(taunt);
                            }
                        }
                    }
                    return;
                }
            }
        }

        if self.view == View::InGame && self.profile.controls.is_movement_or_bomb_key(&code) {
            ev.prevent_default();
        }

        self.input.on_key_down(&code);
    }

    pub(super) fn toggle_pause(&mut self) {
        let Some(ref mut g) = self.active_match else {
            return;
        };
        if g.phase == GamePhase::Finished {
            return;
        }
        g.paused = !g.paused;
        let now_paused = g.paused;
        let rem_secs = (g.time_remaining.ceil() as i32).max(0);
        self.accumulator = 0.0;
        self.input.clear();
        self.sound.play_pause(now_paused);
        if now_paused {
            if let Some(meta) = self.doc.get_element_by_id("pause-match-meta") {
                let era = if self.room.map_id.is_custom() {
                    "Modern"
                } else {
                    "Classic"
                };
                meta.set_text_content(Some(&format!(
                    "{} [{era}] · {}:{:02} left",
                    self.room.map_id.name(),
                    rem_secs / 60,
                    rem_secs % 60
                )));
            }
        }
        if let Some(el) = self.doc.get_element_by_id("ingame-pause-actions") {
            let _ = el.class_list().toggle_with_force("open", now_paused);
        }
    }

    fn open_inline_chat(&mut self) {
        self.inline_chat_open = true;
        self.input.clear();
        if let Some(ref mut g) = self.active_match {
            g.chat_typing = true;
        }
        if let Some(bar) = self.doc.get_element_by_id("inline-chat-form") {
            let _ = bar.class_list().add_1("open");
        }
        if let Some(inp) = self
            .doc
            .get_element_by_id("inline-chat-input")
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        {
            let _ = inp.focus();
        }
    }

    fn close_inline_chat(&mut self) {
        self.inline_chat_open = false;
        if let Some(ref mut g) = self.active_match {
            g.chat_typing = false;
        }
        if let Some(bar) = self.doc.get_element_by_id("inline-chat-form") {
            let _ = bar.class_list().remove_1("open");
        }
        if let Some(inp) = self
            .doc
            .get_element_by_id("inline-chat-input")
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        {
            inp.set_value("");
            let _ = inp.blur();
        }
    }

    fn handle_click(&mut self, ev: &MouseEvent) {
        let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Some(action_el) = target.closest("[data-action]").ok().flatten() else {
            return;
        };
        let Some(action) = action_el.get_attribute("data-action") else {
            return;
        };
        let val = action_el.get_attribute("data-val").unwrap_or_default();

        match action.as_str() {
            "nav" => {
                ev.prevent_default();
                self.sound.play_ui_click();
                let next = match val.as_str() {
                    "title" => View::Title,
                    "lobby" => View::Lobby,
                    "lab" => {
                        self.lab_draft = Some(LabDraft::from_profile(&self.profile));
                        View::Lab
                    }
                    "manual" => View::Manual,
                    "about" => View::About,
                    "settings" => View::Settings,
                    "wiki" => View::Wiki,
                    _ => View::Title,
                };
                self.navigate_to(next, None);
            }
            "win-close" => {
                self.sound.play_ui_click();
                match self.view {
                    View::InGame => self.exit_match_to_lobby(),
                    View::Title => {}
                    _ => self.navigate_to(View::Title, None),
                }
            }
            "toggle-sfx" => self.toggle_sfx(),
            "cycle-spectator-speed" => {
                self.spectator_speed = match self.spectator_speed {
                    1 => 2,
                    2 => 4,
                    _ => 1,
                };
                self.sound.play_ui_click();
                if let Some(btn) = self.doc.get_element_by_id("spectator-speed-btn") {
                    btn.set_text_content(Some(&format!("Speed: {}×", self.spectator_speed)));
                }
            }
            "quick-match" => {
                self.sound.play_ui_click();
                self.room.map_votes.clear_all();
                self.room.max_players = self.room.max_players.max(4);
                while self.room.seats.len() < 4 {
                    self.room.add_bot(&mut self.atlas, &self.doc);
                }
                self.start_match();
            }
            "toggle-demo-pause" => {
                self.demo_paused = !self.demo_paused;
                if let Some(btn) = self.doc.get_element_by_id("demo-pause-btn") {
                    btn.set_text_content(Some(if self.demo_paused { "Resume" } else { "Pause" }));
                }
            }
            "lobby-set-max" => {
                if let Ok(n) = val.parse::<usize>() {
                    self.sound.play_ui_click();
                    self.room.set_max_players(n);
                    self.render_all();
                }
            }
            "lobby-set-diff" => {
                self.sound.play_ui_click();
                if val == "mixed" {
                    self.room.set_mixed_difficulty();
                } else {
                    self.room.set_difficulty(Difficulty::parse_or_default(&val));
                }
                self.render_all();
            }
            "lobby-cycle-diff" => {
                if let Ok(idx) = val.parse::<usize>() {
                    if self.room.cycle_bot_difficulty(idx) {
                        self.sound.play_ui_click();
                        self.render_all();
                    }
                }
            }
            // [CUSTOM FEATURE] Toggle custom mutators or reset to pure 2002 rules
            "lobby-toggle-custom" => {
                self.sound.play_ui_click();
                self.room.toggle_custom_rule(&val);
                self.render_all();
            }
            "lobby-set-timer" => {
                if let Ok(m) = val.parse::<u32>() {
                    self.sound.play_ui_click();
                    self.room.duration_mins = if m >= 20 { 20 } else { 4 };
                    self.render_all();
                }
            }
            "lobby-vote-map" => {
                self.sound.play_ui_click();
                self.room.toggle_vote_for_active(MapId::from_slug(&val));
                self.render_all();
            }
            "lobby-set-voter" => {
                if let Ok(seat_id) = val.parse::<u32>() {
                    self.sound.play_ui_click();
                    self.room.active_voter_seat_id = seat_id;
                    self.render_all();
                }
            }
            "lobby-bots-vote" => {
                self.sound.play_ui_click();
                self.room.bots_cast_votes();
                self.render_all();
            }
            "lobby-clear-votes" => {
                self.sound.play_ui_click();
                self.room.clear_map_votes();
                self.render_all();
            }
            "lobby-add-bot" => {
                self.room.add_bot(&mut self.atlas, &self.doc);
                self.sound.play_ui_click();
                self.render_all();
            }
            "lobby-fill-bots" => {
                while self.room.seats.len() < self.room.max_players {
                    self.room.add_bot(&mut self.atlas, &self.doc);
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lobby-add-p2" => {
                self.room.add_local_p2(&mut self.atlas, &self.doc);
                self.sound.play_ui_click();
                self.render_all();
            }
            "lobby-remove-seat" => {
                if let Ok(id) = val.parse::<u32>() {
                    self.room.remove_seat(id);
                    self.sound.play_ui_click();
                    self.render_all();
                }
            }
            "lobby-cycle-face" => {
                if let Ok(idx) = val.parse::<usize>() {
                    if self.room.cycle_bot_face(idx) {
                        self.sound.play_ui_click();
                        self.render_all();
                    }
                }
            }
            "lobby-cycle-suit" => {
                if let Ok(idx) = val.parse::<usize>() {
                    if self.room.cycle_bot_suit(idx, &mut self.atlas, &self.doc) {
                        self.sound.play_ui_click();
                        self.render_all();
                    }
                }
            }
            "toggle-pause" => self.toggle_pause(),
            "say-gg" => {
                if let Some(ref mut g) = self.active_match {
                    g.say_as_primary("GG!");
                }
                self.sound.play_chat_pop();
            }
            "start-match" | "rematch" => self.start_match(),
            "exit-to-lobby" => {
                self.sound.play_ui_click();
                self.exit_match_to_lobby();
            }
            "lab-suit" => {
                if let Some(ref mut d) = self.lab_draft {
                    d.suit_hex = val;
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            // [CUSTOM FEATURE] Suit helmet face glass (visor) tint preset
            "lab-visor" => {
                if let Some(ref mut d) = self.lab_draft {
                    d.visor_hex = val;
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lab-part" => {
                if let Some((part, delta_s)) = val.split_once(':') {
                    let delta: i32 = delta_s.parse().unwrap_or(0);
                    if let Some(ref mut d) = self.lab_draft {
                        d.step_part(part, delta);
                    }
                    self.sound.play_ui_click();
                    self.render_all();
                }
            }
            "lab-match-face" => {
                if let Some(ref mut d) = self.lab_draft {
                    d.face = FaceConfig::matched(d.face.top);
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lab-random-face" => {
                if let Some(ref mut d) = self.lab_draft {
                    d.randomize_face();
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lab-random-all" => {
                if let Some(ref mut d) = self.lab_draft {
                    d.randomize_all();
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lab-save" => {
                if let Some(draft) = self.lab_draft.take() {
                    draft.commit_to_profile(&mut self.profile);
                    let wanted_suit = self.profile.suit_color();
                    self.atlas.ensure_robot_set(&self.doc, &wanted_suit);
                    self.room.sync_host_profile(&self.profile, &wanted_suit);
                }
                self.sound.play_ui_click();
                self.navigate_to(View::Title, None);
            }
            // [CUSTOM FEATURE] Settings & Controls live rebinding & gamepad assignment
            "rebind-key" => self.toggle_rebind_target(RebindTarget::Keyboard(val)),
            "rebind-pad" => self.toggle_rebind_target(RebindTarget::Gamepad(val)),
            "settings-pad-assign" => {
                if let Some((idx_s, role)) = val.split_once(':') {
                    if let Ok(idx) = idx_s.parse::<u32>() {
                        let gp = &mut self.profile.controls.gamepad;
                        match role {
                            "p1" => {
                                gp.p1_pad = Some(idx);
                                if gp.p2_pad == Some(idx) {
                                    gp.p2_pad = None;
                                }
                            }
                            "p2" => {
                                gp.p2_pad = Some(idx);
                                if gp.p1_pad == Some(idx) {
                                    gp.p1_pad = None;
                                }
                            }
                            _ => {
                                if gp.p1_pad == Some(idx) {
                                    gp.p1_pad = None;
                                }
                                if gp.p2_pad == Some(idx) {
                                    gp.p2_pad = None;
                                }
                            }
                        }
                        self.commit_controls(false);
                        self.refresh_settings_controllers_dom();
                    }
                }
            }
            "settings-deadzone" => {
                let delta: i16 = val.parse().unwrap_or(0);
                let cur = self.profile.controls.gamepad.deadzone_pct as i16;
                self.profile.controls.gamepad.deadzone_pct = (cur + delta).clamp(15, 60) as u8;
                self.commit_controls(true);
            }
            "settings-reset-keys" => {
                let saved_gp = self.profile.controls.gamepad.clone();
                self.profile.controls = ControlBindings {
                    p1: PlayerKeyBindings::p1_default(),
                    p2: PlayerKeyBindings::p2_default(),
                    gamepad: saved_gp,
                    ..ControlBindings::default()
                };
                self.rebind_target = None;
                self.commit_controls(true);
            }
            "settings-reset-pad" => {
                self.profile.controls.gamepad = GamepadBindings::default();
                self.rebind_target = None;
                self.commit_controls(true);
            }
            "toggle-shake" => {
                self.profile.screen_shake = !self.profile.screen_shake;
                self.profile.save();
                self.sound.play_ui_click();
                self.render_all();
            }
            "settings-reset-all" => {
                self.profile.controls = ControlBindings::default();
                self.profile.screen_shake = false;
                self.rebind_target = None;
                self.commit_controls(true);
            }
            // [CUSTOM FEATURE] Internal Teslatron Wiki chapter navigation
            "wiki-tab" => {
                self.sound.play_ui_click();
                self.navigate_to(View::Wiki, Some(WikiSection::from_slug(&val)));
            }
            _ => {}
        }
    }

    fn handle_input(&mut self, ev: &Event) {
        let Some(inp) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        match inp.id().as_str() {
            "lab-name-input" => {
                if let Some(ref mut d) = self.lab_draft {
                    d.name = inp.value();
                }
            }
            "lab-color-picker" => {
                let hex = inp.value();
                if let Some(ref mut d) = self.lab_draft {
                    d.suit_hex = hex;
                }
                self.paint_lab_previews();
            }
            "lab-visor-picker" => {
                let hex = inp.value();
                if let Some(ref mut d) = self.lab_draft {
                    d.visor_hex = hex;
                }
                self.paint_lab_previews();
            }
            _ => {}
        }
    }

    fn handle_change(&mut self, ev: &Event) {
        let Some(inp) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        if inp.id() == "lobby-sd-chk" {
            self.room.sudden_death = inp.checked();
        } else if inp.id() == "lab-color-picker" {
            if let Some(ref mut d) = self.lab_draft {
                d.suit_hex = inp.value();
            }
            self.render_all();
        } else if inp.id() == "lab-visor-picker" {
            if let Some(ref mut d) = self.lab_draft {
                d.visor_hex = inp.value();
            }
            self.render_all();
        } else if inp.get_attribute("data-action").as_deref() == Some("settings-toggle-stick") {
            self.profile.controls.gamepad.use_left_stick = inp.checked();
            self.commit_controls(false);
        }
    }

    fn handle_submit(&mut self, ev: &Event) {
        let Some(form) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let fid = form.id();
        if fid == "lobby-chat-form" {
            ev.prevent_default();
            if let Some(inp) = self
                .doc
                .get_element_by_id("lobby-chat-input")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
            {
                let msg = inp.value().trim().to_string();
                if !msg.is_empty() {
                    inp.set_value("");
                    let author = self.profile.name.clone();
                    self.room.push_chat(false, Some(author), msg);
                    self.sync_lobby_chat_dom();
                }
            }
        } else if fid == "inline-chat-form" {
            ev.prevent_default();
            if let Some(inp) = self
                .doc
                .get_element_by_id("inline-chat-input")
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
            {
                let msg = inp.value().trim().to_string();
                if !msg.is_empty() {
                    if let Some(ref mut g) = self.active_match {
                        g.say_as_primary(&msg);
                    }
                    let author = self.profile.name.clone();
                    self.room.push_chat(false, Some(author), msg);
                }
            }
            self.close_inline_chat();
        }
    }
}
