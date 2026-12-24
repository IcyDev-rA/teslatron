use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Event, HtmlInputElement, KeyboardEvent, MouseEvent, Window};

use crate::config::{Difficulty, FaceConfig};
use crate::custom::quick_taunt_by_index;
use crate::game::GamePhase;
use crate::input::{poll_browser_gamepads, ControlBindings, GamepadBindings, PlayerKeyBindings};
use crate::maps::MapId;

use super::dom::is_typing_target;
use super::state::{LabDraft, RebindTarget, View, WikiSection};
use super::App;

impl App {
    pub(super) fn attach_listeners(
        app: &Rc<RefCell<Self>>,
        window: &Window,
        doc: &Document,
        root: &Element,
    ) {
        {
            let app_ref = Rc::clone(app);
            let cb = Closure::<dyn FnMut(MouseEvent)>::new(move |ev: MouseEvent| {
                if let Ok(mut st) = app_ref.try_borrow_mut() {
                    st.handle_click(&ev);
                }
            });
            let _ = doc.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb.forget();
        }
        {
            let app_ref = Rc::clone(app);
            let cb = Closure::<dyn FnMut(Event)>::new(move |ev: Event| {
                if let Ok(mut st) = app_ref.try_borrow_mut() {
                    st.handle_input(&ev);
                }
            });
            let _ = root.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
            cb.forget();
        }
        {
            let app_ref = Rc::clone(app);
            let cb = Closure::<dyn FnMut(Event)>::new(move |ev: Event| {
                if let Ok(mut st) = app_ref.try_borrow_mut() {
                    st.handle_change(&ev);
                }
            });
            let _ = root.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
            cb.forget();
        }
        {
            let app_ref = Rc::clone(app);
            let cb = Closure::<dyn FnMut(Event)>::new(move |ev: Event| {
                if let Ok(mut st) = app_ref.try_borrow_mut() {
                    st.handle_submit(&ev);
                }
            });
            let _ = root.add_event_listener_with_callback("submit", cb.as_ref().unchecked_ref());
            cb.forget();
        }
        {
            let app_ref = Rc::clone(app);
            let cb = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
                if let Ok(mut st) = app_ref.try_borrow_mut() {
                    st.handle_key_down(&ev);
                }
            });
            let _ = window.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
            cb.forget();
        }
        {
            let app_ref = Rc::clone(app);
            let cb = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
                if let Ok(mut st) = app_ref.try_borrow_mut() {
                    st.input.on_key_up(&ev.code());
                }
            });
            let _ = window.add_event_listener_with_callback("keyup", cb.as_ref().unchecked_ref());
            cb.forget();
        }
        {
            let app_ref = Rc::clone(app);
            let cb = Closure::<dyn FnMut(Event)>::new(move |_ev: Event| {
                if let Ok(mut st) = app_ref.try_borrow_mut() {
                    st.input.clear();
                }
            });
            let _ = window.add_event_listener_with_callback("blur", cb.as_ref().unchecked_ref());
            cb.forget();
        }
        // [CUSTOM FEATURE] Immediate refresh when any USB/Bluetooth controller connects or disconnects
        for event_name in ["gamepadconnected", "gamepaddisconnected"] {
            let app_ref = Rc::clone(app);
            let cb = Closure::<dyn FnMut(Event)>::new(move |_ev: Event| {
                if let Ok(mut st) = app_ref.try_borrow_mut() {
                    let snaps = poll_browser_gamepads(&st.window);
                    let _ = st.input.poll_gamepads(&snaps);
                    st.sync_pad_badge_dom();
                    if st.view == View::Settings {
                        st.refresh_settings_controllers_dom();
                    }
                }
            });
            let _ = window
                .add_event_listener_with_callback(event_name, cb.as_ref().unchecked_ref());
            cb.forget();
        }
    }

    fn handle_key_down(&mut self, ev: &KeyboardEvent) {
        let code = ev.code();

        // [CUSTOM FEATURE] Live hotkey rebind capture on the Settings screen
        if self.view == View::Settings {
            if let Some(target) = self.rebind_target.clone() {
                ev.prevent_default();
                if code == "Escape" {
                    self.rebind_target = None;
                    self.sound.play_ui_click();
                    self.render_all();
                    return;
                }
                if let RebindTarget::Keyboard(slot) = target {
                    if self.profile.controls.set_key_binding(&slot, code) {
                        self.profile.save();
                        self.input.set_bindings(self.profile.controls.clone());
                        self.rebind_target = None;
                        self.sound.play_ui_click();
                        self.render_all();
                    }
                }
                return;
            }
        }

        if self.view == View::InGame && self.inline_chat_open {
            if code == "Escape" {
                ev.prevent_default();
                self.close_inline_chat();
            }
            return;
        }

        if is_typing_target(ev) {
            return;
        }

        if code == self.profile.controls.mute && !ev.ctrl_key() && !ev.meta_key() && !ev.alt_key() {
            ev.prevent_default();
            self.toggle_sfx();
            return;
        }

        if self.view == View::InGame && (code == self.profile.controls.pause || code == "Escape") {
            ev.prevent_default();
            self.toggle_pause();
            return;
        }

        if self.view == View::InGame && code == self.profile.controls.chat {
            let is_paused = self.active_match.as_ref().map(|g| g.paused).unwrap_or(false);
            if !is_paused {
                ev.prevent_default();
                self.open_inline_chat();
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
                            g.say_as_primary(taunt);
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
        self.input.clear();
        self.sound.play_pause(now_paused);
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
                self.rebind_target = None;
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
                self.active_match = None;
                self.match_canvas = None;
                self.inline_chat_open = false;
                if let Some(body) = self.doc.body() {
                    let _ = body.class_list().remove_1("in-match");
                }
                self.view = next;
                self.render_all();
            }
            "win-close" => {
                self.sound.play_ui_click();
                self.rebind_target = None;
                match self.view {
                    View::InGame => self.exit_match_to_lobby(),
                    View::Title => {}
                    _ => {
                        self.view = View::Title;
                        self.render_all();
                    }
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
                self.start_match(true);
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
            "start-match" => self.start_match(true),
            "rematch" => self.start_match(true),
            "exit-to-lobby" => {
                self.sound.play_ui_click();
                self.exit_match_to_lobby();
            }
            "open-inline-chat" => {
                if self.view == View::InGame {
                    self.open_inline_chat();
                }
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
                self.view = View::Title;
                self.render_all();
            }
            // [CUSTOM FEATURE] Settings & Controls live rebinding & gamepad assignment
            "rebind-key" => {
                self.sound.play_ui_click();
                let next = RebindTarget::Keyboard(val);
                self.rebind_target = if self.rebind_target.as_ref() == Some(&next) {
                    None
                } else {
                    Some(next)
                };
                self.render_all();
            }
            "rebind-pad" => {
                self.sound.play_ui_click();
                let next = RebindTarget::Gamepad(val);
                self.rebind_target = if self.rebind_target.as_ref() == Some(&next) {
                    None
                } else {
                    Some(next)
                };
                self.render_all();
            }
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
                        self.profile.save();
                        self.input.set_bindings(self.profile.controls.clone());
                        self.sound.play_ui_click();
                        self.refresh_settings_controllers_dom();
                    }
                }
            }
            "settings-deadzone" => {
                let delta: i16 = val.parse().unwrap_or(0);
                let cur = self.profile.controls.gamepad.deadzone_pct as i16;
                self.profile.controls.gamepad.deadzone_pct = (cur + delta).clamp(15, 60) as u8;
                self.profile.save();
                self.input.set_bindings(self.profile.controls.clone());
                self.sound.play_ui_click();
                self.render_all();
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
                self.profile.save();
                self.input.set_bindings(self.profile.controls.clone());
                self.sound.play_ui_click();
                self.render_all();
            }
            "settings-reset-pad" => {
                self.profile.controls.gamepad = GamepadBindings::default();
                self.rebind_target = None;
                self.profile.save();
                self.input.set_bindings(self.profile.controls.clone());
                self.sound.play_ui_click();
                self.render_all();
            }
            "settings-reset-all" => {
                self.profile.controls = ControlBindings::default();
                self.rebind_target = None;
                self.profile.save();
                self.input.set_bindings(self.profile.controls.clone());
                self.sound.play_ui_click();
                self.render_all();
            }
            // [CUSTOM FEATURE] Internal Teslatron Wiki chapter navigation
            "wiki-tab" => {
                self.wiki_section = WikiSection::from_slug(&val);
                self.sound.play_ui_click();
                self.render_all();
            }
            _ => {}
        }
    }

    fn handle_input(&mut self, ev: &Event) {
        let Some(inp) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        match inp.id().as_str() {
            "lobby-room-name" => self.room.name = inp.value(),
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
            self.profile.save();
            self.input.set_bindings(self.profile.controls.clone());
            self.sound.play_ui_click();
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
