mod dom;
mod events;
mod screens;
mod state;
mod wiki;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlCanvasElement, PopStateEvent, Window};

use crate::artwork::{
    speaker_icon_svg, JAVA_CUP_ICON_SVG, ROBOT_LOGO_SVG, XP_CLOSE_SVG, XP_MAX_SVG, XP_MIN_SVG,
    XP_RESIZE_GRIP_SVG, XP_START_FLAG_SVG,
};
use crate::config::{default_seat_suit, get_rank_tier};
use crate::custom::quick_taunt_by_index;
use crate::game::{Game, GameEvent, MatchConfig, PlayerInputState};
use crate::input::{format_key_code, poll_browser_gamepads, InputState};
use crate::nav::{NavDir, NavHistory};
use crate::profile::UserProfile;
use crate::renderer::ArenaRenderer;
use crate::sound::SoundEngine;
use crate::sprites::SpriteAtlas;

use dom::{escape_html, now_time_string};
use state::{LabDraft, NavEntry, RebindTarget, RoomState, RosterItemDom, View, WikiSection};

/// Root single-page application controller managing screens, RAF loop, audio, and match lifecycle.
pub struct App {
    pub(super) window: Window,
    pub(super) doc: Document,
    pub(super) root: Element,
    pub(super) atlas: SpriteAtlas,
    pub(super) sound: SoundEngine,
    pub(super) input: InputState,
    pub(super) profile: UserProfile,

    pub(super) view: View,
    pub(super) lab_draft: Option<LabDraft>,
    pub(super) lab_anim_elapsed: f64,
    pub(super) room: RoomState,
    /// [CUSTOM FEATURE] Active live key/gamepad rebind target on the Settings screen.
    pub(super) rebind_target: Option<RebindTarget>,
    /// [CUSTOM FEATURE] Active chapter in the internal Teslatron Wiki.
    pub(super) wiki_section: WikiSection,
    /// [CUSTOM FEATURE] Page navigation history stack for mouse side-button & browser back/forward.
    pub(super) nav_history: NavHistory<NavEntry>,
    pub(super) history_api_active: bool,
    pub(super) popstate_seq: u64,
    pub(super) pending_mouse_nav: Option<(NavDir, u64, u8)>,
    pad_taunt_cycle: usize,
    settings_pad_refresh_accum: f64,

    pub(super) demo_game: Option<Game>,
    pub(super) demo_paused: bool,
    pub(super) demo_canvas: Option<HtmlCanvasElement>,

    pub(super) active_match: Option<Game>,
    pub(super) match_canvas: Option<HtmlCanvasElement>,
    pub(super) roster_dom: Vec<RosterItemDom>,
    pub(super) inline_chat_open: bool,
    pub(super) spectator_speed: u8,
    pub(super) held_hotkeys: HashSet<String>,

    last_frame_ms: f64,
    accumulator: f64,
    clock_sync_elapsed: f64,
}

impl App {
    pub fn mount() {
        let window = web_sys::window().expect("window");
        let doc = window.document().expect("document");
        let root = doc.get_element_by_id("app").expect("#app element");

        let mut atlas = SpriteAtlas::build(&doc);
        for i in 0..5 {
            atlas.ensure_robot_set(&doc, &default_seat_suit(i));
        }

        let profile = UserProfile::load();
        let sound = SoundEngine::new(profile.sound_enabled);
        let input = InputState::with_bindings(profile.controls.clone());
        let now = window.performance().map(|p| p.now()).unwrap_or(0.0);
        let room = RoomState::default_for_profile(&profile, &mut atlas, &doc);
        let nav_history = NavHistory::new(NavEntry::new(View::Title, WikiSection::Overview));
        let history_api_active = window
            .history()
            .ok()
            .and_then(|h| {
                h.replace_state_with_url(&JsValue::from_f64(nav_history.current_id() as f64), "", None)
                    .ok()
            })
            .is_some();

        let app = Rc::new(RefCell::new(Self {
            window: window.clone(),
            doc: doc.clone(),
            root: root.clone(),
            atlas,
            sound,
            input,
            profile,
            view: View::Title,
            lab_draft: None,
            lab_anim_elapsed: 0.0,
            room,
            rebind_target: None,
            wiki_section: WikiSection::Overview,
            nav_history,
            history_api_active,
            popstate_seq: 0,
            pending_mouse_nav: None,
            pad_taunt_cycle: 0,
            settings_pad_refresh_accum: 0.0,
            demo_game: None,
            demo_paused: false,
            demo_canvas: None,
            active_match: None,
            match_canvas: None,
            roster_dom: Vec::new(),
            inline_chat_open: false,
            spectator_speed: 1,
            held_hotkeys: HashSet::new(),
            last_frame_ms: now,
            accumulator: 0.0,
            clock_sync_elapsed: 0.0,
        }));

        app.borrow_mut().render_all();
        Self::attach_listeners(&app, &window, &doc, &root);
        Self::start_raf_loop(&app);
    }

    pub(super) fn toggle_sfx(&mut self) {
        let next = !self.sound.enabled;
        self.sound.set_enabled(next);
        self.profile.sound_enabled = next;
        self.profile.save();
        if next {
            self.sound.play_ui_click();
        }
        if let Some(tray_btn) = self.doc.get_element_by_id("xp-tray-sfx-btn") {
            tray_btn.set_inner_html(speaker_icon_svg(next));
            let _ = tray_btn.set_attribute(
                "title",
                if next {
                    "Volume: ON (Press M to mute)"
                } else {
                    "Volume: MUTED (Press M to unmute)"
                },
            );
        }
        if self.view == View::Settings {
            self.render_all();
        }
    }

    pub(super) fn sync_pad_badge_dom(&self) {
        if let Some(el) = self.doc.get_element_by_id("xp-pad-badge") {
            let n = self.input.connected_pads.len();
            el.set_text_content(Some(&format!("Pad: {n}")));
            let _ = el.class_list().toggle_with_force("active", n > 0);
        }
    }

    fn is_spectating_match(&self) -> bool {
        self.active_match
            .as_ref()
            .is_some_and(|g| {
                g.phase == crate::game::GamePhase::Playing
                    && !g.paused
                    && g.all_humans_eliminated()
            })
    }

    fn start_raf_loop(app: &Rc<RefCell<Self>>) {
        type RafCallback = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;
        let f: RafCallback = Rc::new(RefCell::new(None));
        let g = Rc::clone(&f);
        let app_ref = Rc::clone(app);
        let win = app.borrow().window.clone();

        *g.borrow_mut() = Some(Closure::new(move |now_ms: f64| {
            if let Ok(mut st) = app_ref.try_borrow_mut() {
                st.tick_frame(now_ms);
            }
            if let Some(ref cb) = *f.borrow() {
                let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
            }
        }));

        if let Some(ref cb) = *g.borrow() {
            let _ = app
                .borrow()
                .window
                .request_animation_frame(cb.as_ref().unchecked_ref());
        };
    }

    fn tick_frame(&mut self, now_ms: f64) {
        if !now_ms.is_finite() {
            return;
        }
        let delta_secs = (now_ms - self.last_frame_ms) / 1000.0;
        let raw_dt = if delta_secs.is_finite() {
            delta_secs.clamp(0.0, 0.05)
        } else {
            0.0
        };
        self.last_frame_ms = now_ms;

        // [CUSTOM FEATURE] Execute queued mouse side-button navigation if native popstate did not fire
        if let Some((dir, seq, ticks_left)) = self.pending_mouse_nav {
            if ticks_left <= 1 {
                self.pending_mouse_nav = None;
                if self.popstate_seq == seq {
                    self.handle_mouse_nav(dir);
                }
            } else {
                self.pending_mouse_nav = Some((dir, seq, ticks_left - 1));
            }
        }

        // [CUSTOM FEATURE] Poll all connected browser controllers every frame
        let pad_snapshots = poll_browser_gamepads(&self.window);
        let gp_events = self.input.poll_gamepads(&pad_snapshots);
        if gp_events.connected_changed {
            self.sync_pad_badge_dom();
            if self.view == View::Settings {
                self.refresh_settings_controllers_dom();
            }
        }

        if self.view == View::Settings {
            if let Some(RebindTarget::Gamepad(slot)) = self.rebind_target.clone() {
                if let Some((_, btn_idx)) = gp_events.captured_button {
                    if self.profile.controls.set_gamepad_button(&slot, btn_idx) {
                        self.rebind_target = None;
                        self.commit_controls(true);
                        return;
                    }
                }
            }
            if !self.input.connected_pads.is_empty() {
                self.settings_pad_refresh_accum += raw_dt;
                if self.settings_pad_refresh_accum >= 0.1 {
                    self.settings_pad_refresh_accum = 0.0;
                    self.refresh_settings_controllers_dom();
                }
            }
        } else if self.view == View::InGame && !self.inline_chat_open {
            if gp_events.pause_pressed {
                self.toggle_pause();
            }
            if gp_events.taunt_pressed {
                if let Some(ref mut g) = self.active_match {
                    if !g.paused && g.custom_rules.arcade_polish {
                        if let Some(taunt) = quick_taunt_by_index(self.pad_taunt_cycle % 4) {
                            self.pad_taunt_cycle = self.pad_taunt_cycle.wrapping_add(1);
                            g.say_as_primary(taunt);
                        }
                    }
                }
            }
        }

        self.clock_sync_elapsed += raw_dt;
        if self.clock_sync_elapsed >= 15.0 {
            self.clock_sync_elapsed = 0.0;
            if let Some(el) = self.doc.get_element_by_id("xp-tray-clock") {
                el.set_text_content(Some(&now_time_string()));
            }
        }

        if self.view == View::Lab {
            let prev_step = (self.lab_anim_elapsed * 4.5) as u64;
            self.lab_anim_elapsed += raw_dt;
            let cur_step = (self.lab_anim_elapsed * 4.5) as u64;
            if cur_step != prev_step {
                self.paint_lab_robots();
            }
        }

        const FIXED_DT: f64 = 1.0 / 60.0;
        let speed_mult = if self.is_spectating_match() {
            self.spectator_speed.clamp(1, 4) as f64
        } else {
            1.0
        };
        self.accumulator = (self.accumulator + raw_dt * speed_mult).min(FIXED_DT * 12.0);

        let mut pending_events = Vec::new();
        let mut steps = 0u8;
        while self.accumulator >= FIXED_DT && steps < 12 {
            self.accumulator -= FIXED_DT;
            steps += 1;

            if let Some(ref mut game) = self.active_match {
                let p1 = self.input.consume_player_input(0);
                let p2 = self.input.consume_player_input(1);
                game.step(FIXED_DT, p1, p2);
                pending_events.extend(game.drain_events());
                self.input.end_frame();
            } else if !self.demo_paused {
                if let Some(ref mut demo) = self.demo_game {
                    let idle = PlayerInputState::default();
                    demo.step(FIXED_DT, idle, idle);
                    let _ = demo.drain_events();
                }
            }
        }

        if let Some(bar) = self.doc.get_element_by_id("spectator-bar") {
            let _ = bar.class_list().toggle_with_force("open", self.is_spectating_match());
        }

        if self.dispatch_game_events(pending_events) {
            self.update_match_roster_dom();
        }

        if let (Some(ref game), Some(ref canvas)) = (&self.active_match, &self.match_canvas) {
            ArenaRenderer::render_game(canvas, game, &self.atlas, self.profile.screen_shake);
        } else if let (Some(ref demo), Some(ref canvas)) = (&self.demo_game, &self.demo_canvas) {
            ArenaRenderer::render_game(canvas, demo, &self.atlas, false);
        }
    }

    fn dispatch_game_events(&mut self, events: Vec<GameEvent>) -> bool {
        let mut roster_dirty = false;

        for ev in events {
            match ev {
                GameEvent::PlayBombPlant => self.sound.play_bomb_plant(),
                GameEvent::PlayExplosion(r) => self.sound.play_explosion(r),
                GameEvent::PlayPowerUp(k) => self.sound.play_powerup(k),
                GameEvent::PlayDamage => self.sound.play_damage(),
                GameEvent::PlayElimination => self.sound.play_elimination(),
                GameEvent::PlayCountdown(is_go) => self.sound.play_countdown(is_go),
                GameEvent::PlaySuddenDeath => self.sound.play_sudden_death(),
                GameEvent::PlayWallDrop => self.sound.play_wall_drop(),
                GameEvent::PlayVictory => self.sound.play_victory(),
                GameEvent::PlayChatPop => self.sound.play_chat_pop(),
                // [CUSTOM FEATURE] Custom SFX events
                GameEvent::PlayBombKick => self.sound.play_bomb_kick(),
                GameEvent::PlayCallout => self.sound.play_callout(),
                GameEvent::RosterChanged => roster_dirty = true,
                GameEvent::SystemLog(msg) => self.room.push_chat(true, None, msg),
                GameEvent::MatchEnded {
                    p1_won,
                    p1_eliminations,
                    p1_award,
                } => {
                    self.spectator_speed = 1;
                    let delta = self.profile.record_match(
                        p1_won,
                        p1_eliminations,
                        self.room.effective_match_difficulty(),
                    );
                    let tier = get_rank_tier(self.profile.stats.rating);
                    let sign = if delta >= 0 { "+" } else { "" };
                    let elapsed_secs = self
                        .active_match
                        .as_ref()
                        .map(|g| g.elapsed.round() as u32)
                        .unwrap_or(0);
                    let summary = format!(
                        "Arena Rating: {} ({sign}{delta} pts · {})",
                        self.profile.stats.rating, tier.title
                    );
                    if let Some(ref mut g) = self.active_match {
                        g.push_arena_feed(summary.clone());
                    }
                    self.room.push_chat(true, None, summary);
                    let (winner_msg, winner_visual) = self
                        .active_match
                        .as_ref()
                        .map(|g| {
                            let vis = g.winner_id.and_then(|wid| {
                                g.players
                                    .iter()
                                    .find(|p| p.id == wid)
                                    .map(|p| (p.face, p.suit.shaded_bg(0.62)))
                            });
                            (g.winner_message.clone(), vis)
                        })
                        .unwrap_or_else(|| ("Match Over".to_string(), None));

                    if let Some(badge) = self.doc.get_element_by_id("end-outcome-badge") {
                        let (label, cls) = if winner_visual.is_none() {
                            ("DRAW", "end-outcome-badge draw")
                        } else if p1_won {
                            ("VICTORY", "end-outcome-badge")
                        } else {
                            ("DEFEAT", "end-outcome-badge defeat")
                        };
                        badge.set_text_content(Some(label));
                        badge.set_class_name(cls);
                    }
                    if let Some(wrap) = self.doc.get_element_by_id("end-winner-portrait-wrap") {
                        if let Some((ref face, ref bg)) = winner_visual {
                            let _ = wrap.set_attribute("style", &format!("background: {bg};"));
                            if let Some(cv) = self
                                .doc
                                .get_element_by_id("end-winner-face")
                                .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
                            {
                                self.atlas.render_face(&self.doc, face, &cv, false);
                            }
                        } else {
                            let _ = wrap.set_attribute("style", "display: none;");
                        }
                    }
                    if let Some(el) = self.doc.get_element_by_id("end-winner-name") {
                        el.set_text_content(Some(&winner_msg));
                    }
                    if let Some(el) = self.doc.get_element_by_id("end-match-meta") {
                        el.set_text_content(Some(&format!(
                            "{} · {}:{:02}",
                            self.room.map_id.name(),
                            elapsed_secs / 60,
                            elapsed_secs % 60,
                        )));
                    }
                    if let Some(el) = self.doc.get_element_by_id("end-stat-kos") {
                        el.set_text_content(Some(&p1_eliminations.to_string()));
                    }
                    if let Some(el) = self.doc.get_element_by_id("end-stat-rating") {
                        let delta_cls = if delta >= 0 {
                            "end-delta-pos"
                        } else {
                            "end-delta-neg"
                        };
                        el.set_inner_html(&format!(
                            "{} <span class=\"{delta_cls}\">({sign}{delta})</span>",
                            self.profile.stats.rating
                        ));
                    }
                    if let Some(el) = self.doc.get_element_by_id("end-stat-rank") {
                        el.set_text_content(Some(tier.title));
                    }
                    if let Some(el) = self.doc.get_element_by_id("end-award-row") {
                        // [CUSTOM FEATURE] Display custom Post-Match Award row when enabled
                        if let Some(ref a) = p1_award {
                            el.set_text_content(Some(&format!("Award: {a}")));
                            let _ = el.set_attribute("style", "display: block;");
                        } else {
                            let _ = el.set_attribute("style", "display: none;");
                        }
                    }
                    if let Some(el) = self.doc.get_element_by_id("ingame-end-actions") {
                        let _ = el.set_attribute("style", "display: block;");
                    }
                }
            }
        }
        roster_dirty
    }

    pub(super) fn start_match(&mut self) {
        if self.room.seats.len() < 2 {
            return;
        }
        self.room.resolve_match_map();
        self.demo_game = None;
        self.demo_canvas = None;
        self.inline_chat_open = false;
        self.spectator_speed = 1;
        self.accumulator = 0.0;

        for s in &self.room.seats {
            self.atlas.ensure_robot_set(&self.doc, &s.suit);
        }

        self.input.local_two_player = self
            .room
            .seats
            .iter()
            .any(|s| s.local_player_index == Some(1));
        self.input.clear();

        let config = MatchConfig {
            map_id: self.room.map_id,
            duration_secs: (self.room.duration_mins as f64) * 60.0,
            is_preview_demo: false,
            sudden_death_enabled: self.room.sudden_death,
            seed: None,
            // [CUSTOM FEATURE] Pass lobby custom rules into the match simulation
            custom_rules: self.room.custom_rules,
        };
        self.active_match = Some(Game::from_config(config, &self.room.seats));
        self.view = View::InGame;
        if let Some(el) = self
            .doc
            .active_element()
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = el.blur();
        }
        if let Some(body) = self.doc.body() {
            let _ = body.class_list().add_1("in-match");
        }
        self.render_all();
    }

    fn cleanup_match_state(&mut self) {
        self.active_match = None;
        self.match_canvas = None;
        self.roster_dom.clear();
        self.inline_chat_open = false;
        self.spectator_speed = 1;
        self.accumulator = 0.0;
        self.input.clear();
        if let Some(body) = self.doc.body() {
            let _ = body.class_list().remove_1("in-match");
        }
    }

    /// [CUSTOM FEATURE] Navigates to a UI page or Wiki chapter and records it in navigation history.
    pub(super) fn navigate_to(&mut self, view: View, wiki_section: Option<WikiSection>) {
        self.rebind_target = None;
        self.cleanup_match_state();
        if view == View::Lab && self.lab_draft.is_none() {
            self.lab_draft = Some(LabDraft::from_profile(&self.profile));
        }
        if let Some(sec) = wiki_section {
            self.wiki_section = sec;
        }
        self.view = view;
        let entry = NavEntry::new(self.view, self.wiki_section);
        if let Some(id) = self.nav_history.push(entry) {
            if self.history_api_active {
                if let Ok(h) = self.window.history() {
                    let _ = h.push_state_with_url(&JsValue::from_f64(id as f64), "", None);
                }
            }
        }
        self.render_all();
    }

    fn apply_nav_entry(&mut self, entry: NavEntry) {
        self.rebind_target = None;
        if self.view == View::InGame {
            self.room.map_votes.clear_all();
        }
        self.cleanup_match_state();
        if entry.view == View::Lab && self.lab_draft.is_none() {
            self.lab_draft = Some(LabDraft::from_profile(&self.profile));
        }
        self.view = entry.view;
        self.wiki_section = entry.wiki_section;
        self.sound.play_ui_click();
        self.render_all();
    }

    pub(super) fn handle_popstate(&mut self, ev: &PopStateEvent) {
        self.popstate_seq = self.popstate_seq.wrapping_add(1);
        self.pending_mouse_nav = None;
        let Some(id_f) = ev.state().as_f64() else {
            return;
        };
        if !id_f.is_finite() || id_f < 0.0 {
            return;
        }
        let id = id_f.round() as u64;
        if let Some(entry) = self.nav_history.jump_to_id(id) {
            if self.view != entry.view || self.wiki_section != entry.wiki_section {
                self.apply_nav_entry(entry);
            }
        }
    }

    pub(super) fn handle_mouse_nav(&mut self, dir: NavDir) {
        match dir {
            NavDir::Back => {
                if self.view == View::InGame {
                    self.sound.play_ui_click();
                    self.exit_match_to_lobby();
                    return;
                }
                if !self.nav_history.can_go_back() {
                    return;
                }
                if self.history_api_active
                    && self.window.history().and_then(|h| h.back()).is_ok()
                {
                    return;
                }
                if let Some(entry) = self.nav_history.go_back() {
                    self.apply_nav_entry(entry);
                }
            }
            NavDir::Forward => {
                if self.view == View::InGame || !self.nav_history.can_go_forward() {
                    return;
                }
                if self.history_api_active
                    && self.window.history().and_then(|h| h.forward()).is_ok()
                {
                    return;
                }
                if let Some(entry) = self.nav_history.go_forward() {
                    self.apply_nav_entry(entry);
                }
            }
        }
    }

    pub(super) fn exit_match_to_lobby(&mut self) {
        self.room.map_votes.clear_all();
        self.navigate_to(View::Lobby, None);
    }

    pub(super) fn render_all(&mut self) {
        if self.view != View::Title {
            self.demo_game = None;
            self.demo_canvas = None;
        }

        let (win_title, doc_title, status_left, status_right) = match self.view {
            View::Title => (
                "Teslatron — Ninja Games".to_string(),
                "Teslatron | Title Screen",
                "Ready".to_string(),
                String::new(),
            ),
            View::Lobby => (
                format!("Teslatron — Match Lobby ({})", self.room.vote_summary_label()),
                "Teslatron | Lobby",
                "START GAME when ready".to_string(),
                String::new(),
            ),
            View::Lab => (
                "Teslatron — Character Lab".to_string(),
                "Teslatron | Character Lab",
                "Click Save Pilot to keep changes".to_string(),
                String::new(),
            ),
            View::Manual => (
                "Teslatron — How to Play".to_string(),
                "Teslatron | How to Play",
                "Arcade Manual".to_string(),
                String::new(),
            ),
            View::About => (
                "Teslatron — Hall of Fame & Ranks".to_string(),
                "Teslatron | Hall of Fame",
                "GlobalFun Era Tribute · 8 Rank Tiers".to_string(),
                String::new(),
            ),
            View::Settings => (
                "Teslatron — Settings & Controls".to_string(),
                "Teslatron | Settings & Controls",
                "Changes save automatically".to_string(),
                String::new(),
            ),
            View::Wiki => (
                format!("Teslatron Wiki — {}", self.wiki_section.title()),
                "Teslatron | Wiki & History",
                "Historical Archive & Credits".to_string(),
                String::new(),
            ),
            View::InGame => {
                // [CUSTOM FEATURE] Surface active custom mutators, Modern map badge, & custom hotkeys
                let map_era = if self.room.map_id.is_custom() {
                    " [Modern]"
                } else {
                    " [Classic]"
                };
                let rules_tag = if self.room.custom_rules.has_gameplay_mutators() {
                    format!(" · {}", self.room.custom_rules.active_summary())
                } else {
                    String::new()
                };
                let cb = &self.profile.controls;
                (
                    "Game".to_string(),
                    "Teslatron | Game",
                    "Java Applet Window".to_string(),
                    format!(
                        "{}{map_era}{rules_tag} · {} bomb · {} chat · {} pause",
                        self.room.map_id.name(),
                        format_key_code(&cb.p1.bomb),
                        format_key_code(&cb.chat),
                        format_key_code(&cb.pause),
                    ),
                )
            }
        };
        self.doc.set_title(doc_title);

        let sound_on = self.sound.enabled;
        let pad_count = self.input.connected_pads.len();
        let pad_badge_cls = if pad_count > 0 {
            "xp-pad-badge active"
        } else {
            "xp-pad-badge"
        };
        let pad_badge_lbl = format!("Pad: {pad_count}");
        let in_game_cls = if self.view == View::InGame {
            "in-game-mode"
        } else {
            ""
        };
        let win_icon = if self.view == View::InGame {
            JAVA_CUP_ICON_SVG
        } else {
            ROBOT_LOGO_SVG
        };
        let clock_str = now_time_string();
        let tray_sfx_title = if sound_on {
            "Volume: ON (Press M to mute)"
        } else {
            "Volume: MUTED (Press M to unmute)"
        };
        let status_right_html = if status_right.is_empty() {
            String::new()
        } else {
            format!(
                r#"<div class="xp-status-sep" aria-hidden="true"></div><span class="xp-status-pane">{}</span>"#,
                escape_html(&status_right)
            )
        };

        self.root.set_inner_html(&format!(
            r##"
            <div class="desktop-stage">
              <div class="xp-window {in_game_cls}">
                <div class="xp-titlebar">
                  <div class="xp-title-left">
                    <span class="xp-title-icon">{win_icon}</span>
                    <span class="xp-title-text">{win_title}</span>
                  </div>
                  <div class="xp-title-controls">
                    <button type="button" class="xp-win-btn min" data-action="nav" data-val="title" title="Main Menu" aria-label="Minimize to Main Menu">{min_svg}</button>
                    <button type="button" class="xp-win-btn max" data-action="nav" data-val="lobby" title="Match Lobby" aria-label="Match Lobby">{max_svg}</button>
                    <button type="button" class="xp-win-btn close" data-action="win-close" title="Back / Exit Match" aria-label="Close">{close_svg}</button>
                  </div>
                </div>

                <div class="xp-window-frame">
                  <div class="xp-body" id="xp-body"></div>

                  <div class="xp-statusbar">
                    <div class="xp-status-left">
                      <span class="xp-status-applet">{status_left}</span>
                    </div>
                    <div class="xp-status-right">
                      {status_right_html}
                      <button type="button" class="{pad_badge_cls}" id="xp-pad-badge" data-action="nav" data-val="settings" title="Settings &amp; Connected Controllers">{pad_badge_lbl}</button>
                      <span class="xp-resize-grip" aria-hidden="true">{grip_svg}</span>
                    </div>
                  </div>
                </div>
              </div>
            </div>

            <div class="xp-taskbar" role="region" aria-label="Windows XP Taskbar">
              <button type="button" class="xp-start-btn" data-action="nav" data-val="title" title="Return to Title Screen">
                {start_flag}
                <span class="xp-start-label">start</span>
              </button>
              <div class="xp-task-strip">
                <button type="button" class="xp-task-btn active" data-action="nav" data-val="lobby" title="Active Window">
                  <span class="xp-task-icon">{win_icon}</span>
                  <span class="xp-task-title">{win_title}</span>
                </button>
              </div>
              <div class="xp-tray">
                <button type="button" class="xp-tray-sfx" id="xp-tray-sfx-btn" data-action="toggle-sfx" title="{tray_sfx_title}">{spk}</button>
                <span class="xp-tray-clock" id="xp-tray-clock">{clock_str}</span>
              </div>
            </div>
            "##,
            in_game_cls = in_game_cls,
            win_icon = win_icon,
            win_title = escape_html(&win_title),
            min_svg = XP_MIN_SVG,
            max_svg = XP_MAX_SVG,
            close_svg = XP_CLOSE_SVG,
            status_left = escape_html(&status_left),
            status_right_html = status_right_html,
            pad_badge_cls = pad_badge_cls,
            pad_badge_lbl = pad_badge_lbl,
            spk = speaker_icon_svg(sound_on),
            tray_sfx_title = tray_sfx_title,
            grip_svg = XP_RESIZE_GRIP_SVG,
            start_flag = XP_START_FLAG_SVG,
            clock_str = escape_html(&clock_str),
        ));

        let Some(body) = self.doc.get_element_by_id("xp-body") else {
            return;
        };
        match self.view {
            View::Title => self.render_title_screen(&body),
            View::Lobby => self.render_lobby_screen(&body),
            View::Lab => self.render_lab_screen(&body),
            View::Manual => self.render_manual_screen(&body),
            View::About => self.render_about_screen(&body),
            View::Settings => self.render_settings_screen(&body),
            View::Wiki => self.render_wiki_screen(&body),
            View::InGame => self.render_ingame_screen(&body),
        }
    }
}
