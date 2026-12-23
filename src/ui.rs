use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{
    Document, Element, Event, HtmlCanvasElement, HtmlElement, HtmlInputElement, KeyboardEvent,
    MouseEvent, Window,
};

use crate::artwork::{speaker_icon_svg, ROBOT_LOGO_SVG};
use crate::config::{
    bot_face_preset, default_seat_suit, get_rank_tier, next_rank_tier, Difficulty, Direction,
    FaceConfig, PowerUpType, SuitColor, CLASSIC_LEGENDS, FACE_COUNT, GAME_HEIGHT, GAME_WIDTH,
    MAX_BOMBS, RANK_TIERS, SUIT_PRESETS,
};
use crate::entities::SeatConfig;
use crate::game::{Game, GameEvent, GamePhase, PlayerInputState};
use crate::input::InputState;
use crate::maps::MapId;
use crate::profile::UserProfile;
use crate::renderer::{render_game, render_map_preview};
use crate::rng::Rng;
use crate::sound::SoundEngine;
use crate::sprites::SpriteAtlas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Title,
    Lobby,
    Lab,
    Manual,
    About,
    InGame,
}

struct ChatMessage {
    is_system: bool,
    author: Option<String>,
    text: String,
    time: String,
}

struct RoomState {
    name: String,
    map_id: MapId,
    max_players: usize,
    difficulty: Difficulty,
    duration_mins: u32, // 4 (Modern) or 20 (Classic 2000s applet!)
    sudden_death: bool,
    auto_return_lobby: bool,
    seats: Vec<SeatConfig>,
    chat: Vec<ChatMessage>,
    next_seat_id: u32,
}

struct LabDraft {
    name: String,
    suit_hex: String,
    face: FaceConfig,
}

struct RosterItemDom {
    player_id: u32,
    card: Element,
    avatar_canvas: HtmlCanvasElement,
    was_alive: bool,
}

pub struct App {
    window: Window,
    doc: Document,
    root: Element,
    atlas: SpriteAtlas,
    sound: SoundEngine,
    input: InputState,
    profile: UserProfile,

    view: View,
    lab_draft: Option<LabDraft>,
    lab_anim_elapsed: f64,
    room: RoomState,

    demo_game: Option<Game>,
    demo_paused: bool,
    demo_canvas: Option<HtmlCanvasElement>,

    active_match: Option<Game>,
    match_canvas: Option<HtmlCanvasElement>,
    roster_dom: Vec<RosterItemDom>,
    inline_chat_open: bool,

    last_frame_ms: f64,
    accumulator: f64,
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
        let host_suit = profile.suit_color();
        atlas.ensure_robot_set(&doc, &host_suit);

        let sound = SoundEngine::new(profile.sound_enabled);
        let now = window.performance().map(|p| p.now()).unwrap_or(0.0);

        let room = Self::build_default_room(&profile, &mut atlas, &doc);

        let app = Rc::new(RefCell::new(Self {
            window: window.clone(),
            doc: doc.clone(),
            root: root.clone(),
            atlas,
            sound,
            input: InputState::default(),
            profile,
            view: View::Title,
            lab_draft: None,
            lab_anim_elapsed: 0.0,
            room,
            demo_game: None,
            demo_paused: false,
            demo_canvas: None,
            active_match: None,
            match_canvas: None,
            roster_dom: Vec::new(),
            inline_chat_open: false,
            last_frame_ms: now,
            accumulator: 0.0,
        }));

        app.borrow_mut().render_all();
        Self::attach_listeners(&app, &window, &doc, &root);
        Self::start_raf_loop(&app);
    }

    fn build_default_room(profile: &UserProfile, atlas: &mut SpriteAtlas, doc: &Document) -> RoomState {
        let host_suit = profile.suit_color();
        atlas.ensure_robot_set(doc, &host_suit);
        let host = SeatConfig {
            id: 1,
            name: profile.name.clone(),
            is_bot: false,
            is_host: true,
            local_player_index: Some(0),
            difficulty: Difficulty::Classic,
            suit: host_suit,
            face: profile.face,
        };
        let mut room = RoomState {
            name: format!("{}'s Arena", profile.name),
            map_id: MapId::Standard,
            max_players: 4,
            difficulty: Difficulty::Classic,
            duration_mins: 4,
            sudden_death: true,
            auto_return_lobby: false,
            seats: vec![host],
            chat: vec![ChatMessage {
                is_system: true,
                author: None,
                text: format!("{} opened the room.", profile.name),
                time: now_time_string(),
            }],
            next_seat_id: 2,
        };
        // Pre-populate 3 classic bots so players can jump right in or tweak seats
        for _ in 0..3 {
            Self::push_bot_into_room(&mut room, atlas, doc);
        }
        room
    }

    fn attach_listeners(app: &Rc<RefCell<Self>>, window: &Window, doc: &Document, root: &Element) {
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
    }

    fn handle_key_down(&mut self, ev: &KeyboardEvent) {
        let code = ev.code();

        // Handle Escape when inline in-game chat is open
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

        // Mid-match Pause toggle (P or Escape)
        if self.view == View::InGame && (code == "KeyP" || code == "Escape") {
            ev.prevent_default();
            self.toggle_pause();
            return;
        }

        // Authentic original Java Applet feature: press ENTER or just start typing to send speech bubbles!
        if self.view == View::InGame && code == "Enter" {
            let is_paused = self.active_match.as_ref().map(|g| g.paused).unwrap_or(false);
            if !is_paused {
                ev.prevent_default();
                self.open_inline_chat(None);
            }
            return;
        }

        if self.view == View::InGame
            && matches!(
                code.as_str(),
                "ArrowUp"
                    | "ArrowDown"
                    | "ArrowLeft"
                    | "ArrowRight"
                    | "Space"
                    | "KeyW"
                    | "KeyA"
                    | "KeyS"
                    | "KeyD"
                    | "ShiftLeft"
                    | "KeyE"
                    | "KeyQ"
            )
        {
            ev.prevent_default();
            self.input.on_key_down(&code);
            return;
        }

        // Instant type-to-chat for non-control printable keys (e.g. typing "gg!" then Enter)
        // Focusing the input synchronously without prevent_default lets the browser insert the character once cleanly.
        if self.view == View::InGame && !ev.ctrl_key() && !ev.meta_key() && !ev.alt_key() {
            let is_paused = self.active_match.as_ref().map(|g| g.paused).unwrap_or(false);
            let key = ev.key();
            if !is_paused && key.chars().count() == 1 && !key.chars().all(|c| c.is_whitespace()) {
                self.open_inline_chat(None);
                return;
            }
        }

        self.input.on_key_down(&code);
    }

    fn toggle_pause(&mut self) {
        let Some(ref mut g) = self.active_match else { return };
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

    fn open_inline_chat(&mut self, initial_char: Option<&str>) {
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
            if let Some(ch) = initial_char {
                inp.set_value(ch);
            }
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

    fn start_raf_loop(app: &Rc<RefCell<Self>>) {
        let f: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        let g = Rc::clone(&f);
        let app_ref = Rc::clone(app);

        *g.borrow_mut() = Some(Closure::new(move |now_ms: f64| {
            if let Ok(mut st) = app_ref.try_borrow_mut() {
                st.tick_frame(now_ms);
                if let Some(ref cb) = *f.borrow() {
                    let _ = st.window.request_animation_frame(cb.as_ref().unchecked_ref());
                }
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
        let raw_dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);
        self.last_frame_ms = now_ms;

        // Live walk & victory animations in Character Lab
        if self.view == View::Lab {
            let prev_step = (self.lab_anim_elapsed * 6.5) as u64;
            self.lab_anim_elapsed += raw_dt;
            let cur_step = (self.lab_anim_elapsed * 6.5) as u64;
            if cur_step != prev_step {
                self.paint_lab_robots();
            }
        }

        const FIXED_DT: f64 = 1.0 / 60.0;
        self.accumulator += raw_dt;

        let mut pending_events = Vec::new();

        while self.accumulator >= FIXED_DT {
            self.accumulator -= FIXED_DT;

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

        let mut should_return_lobby = false;
        let mut roster_dirty = false;

        for ev in pending_events {
            match ev {
                GameEvent::PlayBombPlant => self.sound.play_bomb_plant(),
                GameEvent::PlayExplosion(r) => self.sound.play_explosion(r),
                GameEvent::PlayPowerUp(k) => self.sound.play_powerup(k),
                GameEvent::PlayDamage => self.sound.play_damage(),
                GameEvent::PlayElimination => self.sound.play_elimination(),
                GameEvent::PlayCountdown(is_go) => self.sound.play_countdown(is_go),
                GameEvent::PlayVictory => self.sound.play_victory(),
                GameEvent::PlayChatPop => self.sound.play_chat_pop(),
                GameEvent::RosterChanged => roster_dirty = true,
                GameEvent::SystemLog(msg) => {
                    self.push_room_chat(true, None, msg);
                }
                GameEvent::MatchEnded {
                    p1_won,
                    p1_eliminations,
                    ..
                } => {
                    let delta = self
                        .profile
                        .record_match(p1_won, p1_eliminations, self.room.difficulty);
                    let tier = get_rank_tier(self.profile.stats.rating);
                    let sign = if delta >= 0 { "+" } else { "" };
                    let summary = format!(
                        "Arena Rating: {} ({sign}{delta} pts · {})",
                        self.profile.stats.rating, tier.title
                    );
                    if let Some(ref mut g) = self.active_match {
                        g.push_arena_feed(summary.clone());
                    }
                    self.push_room_chat(true, None, summary);
                    if let Some(el) = self.doc.get_element_by_id("ingame-end-actions") {
                        let _ = el.set_attribute("style", "display: flex;");
                    }
                }
                GameEvent::ReturnToLobby => should_return_lobby = true,
            }
        }

        if roster_dirty {
            self.update_match_roster_dom();
        }
        if should_return_lobby {
            self.exit_match_to_lobby();
            return;
        }

        if let (Some(ref game), Some(ref canvas)) = (&self.active_match, &self.match_canvas) {
            render_game(canvas, game, &self.atlas);
        } else if let (Some(ref demo), Some(ref canvas)) = (&self.demo_game, &self.demo_canvas) {
            render_game(canvas, demo, &self.atlas);
        }
    }

    // -------------------------------------------------------------------------
    // Delegated UI Event Handlers
    // -------------------------------------------------------------------------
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
                        self.lab_draft = Some(LabDraft {
                            name: self.profile.name.clone(),
                            suit_hex: self.profile.suit_hex.clone(),
                            face: self.profile.face,
                        });
                        View::Lab
                    }
                    "manual" => View::Manual,
                    "about" => View::About,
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
                match self.view {
                    View::InGame => self.exit_match_to_lobby(),
                    View::Title => {}
                    _ => {
                        self.view = View::Title;
                        self.render_all();
                    }
                }
            }
            "toggle-sfx" => {
                let next = !self.sound.enabled;
                self.sound.enabled = next;
                self.profile.sound_enabled = next;
                self.profile.save();
                if next {
                    self.sound.play_ui_click();
                }
                if let Some(btn) = self.doc.get_element_by_id("xp-sfx-btn") {
                    btn.set_inner_html(&format!(
                        "{} <span>{}</span>",
                        speaker_icon_svg(next),
                        if next { "SFX: ON" } else { "SFX: OFF" }
                    ));
                }
            }
            "quick-match" => {
                self.sound.play_ui_click();
                // Ensure at least 4 players on Standard for instant arcade action
                self.room.map_id = MapId::Standard;
                self.room.max_players = self.room.max_players.max(4);
                while self.room.seats.len() < 4 {
                    Self::push_bot_into_room(&mut self.room, &mut self.atlas, &self.doc);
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
                    self.room.max_players = n.clamp(2, 5);
                    if self.room.seats.len() > self.room.max_players {
                        self.room.seats.truncate(self.room.max_players);
                    }
                    self.render_all();
                }
            }
            "lobby-set-diff" => {
                self.sound.play_ui_click();
                let d = Difficulty::from_str(&val);
                self.room.difficulty = d;
                for s in &mut self.room.seats {
                    if s.is_bot {
                        s.difficulty = d;
                    }
                }
                self.render_all();
            }
            "lobby-set-timer" => {
                if let Ok(m) = val.parse::<u32>() {
                    self.sound.play_ui_click();
                    self.room.duration_mins = if m >= 20 { 20 } else { 4 };
                    self.render_all();
                }
            }
            "lobby-set-map" => {
                self.sound.play_ui_click();
                self.room.map_id = MapId::from_slug(&val);
                self.render_all();
            }
            "lobby-add-bot" => {
                Self::push_bot_into_room(&mut self.room, &mut self.atlas, &self.doc);
                self.sound.play_ui_click();
                self.render_all();
            }
            "lobby-fill-bots" => {
                while self.room.seats.len() < self.room.max_players {
                    Self::push_bot_into_room(&mut self.room, &mut self.atlas, &self.doc);
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lobby-add-p2" => {
                self.add_local_p2();
                self.sound.play_ui_click();
                self.render_all();
            }
            "lobby-remove-seat" => {
                if let Ok(id) = val.parse::<u32>() {
                    self.remove_seat(id);
                    self.sound.play_ui_click();
                    self.render_all();
                }
            }
            "lobby-cycle-face" => {
                if let Ok(idx) = val.parse::<usize>() {
                    let mut rng = Rng::from_entropy();
                    if let Some(seat) = self.room.seats.get_mut(idx) {
                        if !seat.is_host {
                            seat.face = FaceConfig {
                                top: rng.gen_range(FACE_COUNT as usize) as u8,
                                mid: rng.gen_range(FACE_COUNT as usize) as u8,
                                bot: rng.gen_range(FACE_COUNT as usize) as u8,
                            };
                            self.sound.play_ui_click();
                            self.render_all();
                        }
                    }
                }
            }
            "lobby-cycle-suit" => {
                if let Ok(idx) = val.parse::<usize>() {
                    let new_suit = if let Some(seat) = self.room.seats.get_mut(idx) {
                        if !seat.is_host {
                            let cur_i = SUIT_PRESETS
                                .iter()
                                .position(|(_, h)| h.eq_ignore_ascii_case(&seat.suit.hex))
                                .unwrap_or(0);
                            let next = default_seat_suit((cur_i + 1) % SUIT_PRESETS.len());
                            seat.suit = next.clone();
                            Some(next)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(suit) = new_suit {
                        self.atlas.ensure_robot_set(&self.doc, &suit);
                        self.sound.play_ui_click();
                        self.render_all();
                    }
                }
            }
            "toggle-pause" => {
                self.toggle_pause();
            }
            "say-gg" => {
                if let Some(ref mut g) = self.active_match {
                    g.say_as_primary("GG!");
                }
                self.sound.play_chat_pop();
            }
            "start-match" | "rematch" => {
                self.start_match();
            }
            "exit-to-lobby" => {
                self.sound.play_ui_click();
                self.exit_match_to_lobby();
            }
            "open-inline-chat" => {
                if self.view == View::InGame {
                    self.open_inline_chat(None);
                }
            }
            "lab-suit" => {
                if let Some(ref mut d) = self.lab_draft {
                    d.suit_hex = val;
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lab-part" => {
                if let Some((part, delta_s)) = val.split_once(':') {
                    let delta: i32 = delta_s.parse().unwrap_or(0);
                    if let Some(ref mut d) = self.lab_draft {
                        let step = |cur: u8| -> u8 {
                            ((cur as i32 + delta).rem_euclid(FACE_COUNT as i32)) as u8
                        };
                        match part {
                            "top" => d.face.top = step(d.face.top),
                            "mid" => d.face.mid = step(d.face.mid),
                            "bot" => d.face.bot = step(d.face.bot),
                            _ => {}
                        }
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
                let mut rng = Rng::from_entropy();
                if let Some(ref mut d) = self.lab_draft {
                    d.face = FaceConfig {
                        top: rng.gen_range(FACE_COUNT as usize) as u8,
                        mid: rng.gen_range(FACE_COUNT as usize) as u8,
                        bot: rng.gen_range(FACE_COUNT as usize) as u8,
                    };
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lab-random-all" => {
                let mut rng = Rng::from_entropy();
                if let Some(ref mut d) = self.lab_draft {
                    d.face = FaceConfig {
                        top: rng.gen_range(FACE_COUNT as usize) as u8,
                        mid: rng.gen_range(FACE_COUNT as usize) as u8,
                        bot: rng.gen_range(FACE_COUNT as usize) as u8,
                    };
                    d.suit_hex = SUIT_PRESETS[rng.gen_range(SUIT_PRESETS.len())].1.to_string();
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "lab-save" => {
                if let Some(draft) = self.lab_draft.take() {
                    let clean = draft.name.trim();
                    if !clean.is_empty() {
                        self.profile.name = clean.to_string();
                    }
                    self.profile.suit_hex = draft.suit_hex;
                    self.profile.face = draft.face.normalized();
                    self.profile.save();

                    let wanted_suit = self.profile.suit_color();
                    self.atlas.ensure_robot_set(&self.doc, &wanted_suit);

                    if let Some(host) = self.room.seats.first_mut() {
                        let old_suit = host.suit.clone();
                        host.name = self.profile.name.clone();
                        host.face = self.profile.face;
                        host.suit = wanted_suit.clone();
                        for seat in self.room.seats.iter_mut().skip(1) {
                            if seat.suit.primary == wanted_suit.primary {
                                seat.suit = old_suit.clone();
                            }
                        }
                    }
                }
                self.sound.play_ui_click();
                self.view = View::Title;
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
                    self.push_room_chat(false, Some(author), msg);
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
                    self.push_room_chat(false, Some(author), msg);
                }
            }
            self.close_inline_chat();
        }
    }

    // -------------------------------------------------------------------------
    // Room Helpers
    // -------------------------------------------------------------------------
    fn next_free_suit(seats: &[SeatConfig]) -> SuitColor {
        let used: HashSet<[u8; 3]> = seats.iter().map(|s| s.suit.primary).collect();
        for i in 0..SUIT_PRESETS.len() {
            let cand = default_seat_suit(i);
            if !used.contains(&cand.primary) {
                return cand;
            }
        }
        default_seat_suit(seats.len())
    }

    fn push_bot_into_room(room: &mut RoomState, atlas: &mut SpriteAtlas, doc: &Document) {
        if room.seats.len() >= room.max_players {
            return;
        }
        let suit = Self::next_free_suit(&room.seats);
        let prefix = match room.difficulty {
            Difficulty::Ruthless => "Ruthless Bot",
            Difficulty::Smart => "Smart Bot",
            Difficulty::Classic => "Classic Bot",
        };
        let mut num = 2usize;
        while room.seats.iter().any(|s| s.name == format!("{prefix} {num}")) {
            num += 1;
        }
        let bot_name = format!("{prefix} {num}");
        let seat_id = room.next_seat_id;
        room.next_seat_id += 1;
        let face = bot_face_preset(room.seats.len());
        room.seats.push(SeatConfig {
            id: seat_id,
            name: bot_name.clone(),
            is_bot: true,
            is_host: false,
            local_player_index: None,
            difficulty: room.difficulty,
            suit: suit.clone(),
            face,
        });
        room.chat.push(ChatMessage {
            is_system: true,
            author: None,
            text: format!("{bot_name} joined."),
            time: now_time_string(),
        });
        atlas.ensure_robot_set(doc, &suit);
    }

    fn add_local_p2(&mut self) {
        if self.room.seats.len() >= self.room.max_players {
            return;
        }
        if self.room.seats.iter().any(|s| s.local_player_index == Some(1)) {
            return;
        }
        let suit = Self::next_free_suit(&self.room.seats);
        let seat_id = self.room.next_seat_id;
        self.room.next_seat_id += 1;
        self.room.seats.push(SeatConfig {
            id: seat_id,
            name: "Player 2".into(),
            is_bot: false,
            is_host: false,
            local_player_index: Some(1),
            difficulty: self.room.difficulty,
            suit: suit.clone(),
            face: bot_face_preset(1),
        });
        self.push_room_chat(true, None, "Player 2 (WASD + Shift/E) joined.".into());
        self.atlas.ensure_robot_set(&self.doc, &suit);
    }

    fn remove_seat(&mut self, seat_id: u32) {
        if let Some(pos) = self.room.seats.iter().position(|s| s.id == seat_id && !s.is_host) {
            let removed = self.room.seats.remove(pos);
            self.push_room_chat(true, None, format!("{} left the room.", removed.name));
        }
    }

    fn push_room_chat(&mut self, is_system: bool, author: Option<String>, text: String) {
        self.room.chat.push(ChatMessage {
            is_system,
            author,
            text,
            time: now_time_string(),
        });
        if self.room.chat.len() > 60 {
            self.room.chat.remove(0);
        }
    }

    // -------------------------------------------------------------------------
    // Match Start / Exit
    // -------------------------------------------------------------------------
    fn start_match(&mut self) {
        if self.room.seats.len() < 2 {
            return;
        }
        self.demo_game = None;
        self.demo_canvas = None;
        self.inline_chat_open = false;

        for s in &self.room.seats {
            self.atlas.ensure_robot_set(&self.doc, &s.suit);
        }

        let has_p2 = self.room.seats.iter().any(|s| s.local_player_index == Some(1));
        self.input.local_two_player = has_p2;
        self.input.clear();

        let game = Game::new_with_duration(
            self.room.map_id,
            &self.room.seats,
            false,
            self.room.sudden_death,
            self.room.auto_return_lobby,
            (self.room.duration_mins as f64) * 60.0,
            None,
        );

        self.active_match = Some(game);
        self.view = View::InGame;
        if let Some(body) = self.doc.body() {
            let _ = body.class_list().add_1("in-match");
        }
        self.render_all();
    }

    fn exit_match_to_lobby(&mut self) {
        self.active_match = None;
        self.match_canvas = None;
        self.roster_dom.clear();
        self.inline_chat_open = false;
        self.input.clear();
        if let Some(body) = self.doc.body() {
            let _ = body.class_list().remove_1("in-match");
        }
        self.view = View::Lobby;
        self.render_all();
    }

    // -------------------------------------------------------------------------
    // Main Window Chrome & View Renderer
    // -------------------------------------------------------------------------
    fn render_all(&mut self) {
        if self.view != View::Title {
            self.demo_game = None;
            self.demo_canvas = None;
        }

        let rank_tier = get_rank_tier(self.profile.stats.rating);
        let (win_title, doc_title, status_right) = match self.view {
            View::Title => (
                "Teslatron — Ninja Games".to_string(),
                "Teslatron | Title Screen",
                format!(
                    "{} ({} pts) · {}W / {} KOs",
                    rank_tier.title,
                    self.profile.stats.rating,
                    self.profile.stats.wins,
                    self.profile.stats.eliminations
                ),
            ),
            View::Lobby => (
                format!("Teslatron — Match Lobby ({})", self.room.map_id.name()),
                "Teslatron | Lobby",
                "Click bot faces/colors to customize · START GAME when ready".to_string(),
            ),
            View::Lab => (
                "Teslatron — Character Lab".to_string(),
                "Teslatron | Character Lab",
                "33 × 33 × 33 Face Slicer + Live RGB Suit Paint".to_string(),
            ),
            View::Manual => (
                "Teslatron — How to Play".to_string(),
                "Teslatron | How to Play",
                "Arrows/WASD Move · Space Bomb · Enter Chat · P Pause".to_string(),
            ),
            View::About => (
                "Teslatron — Hall of Fame & Ranks".to_string(),
                "Teslatron | Hall of Fame",
                format!(
                    "Arena Rating: {} pts · Rank: {}",
                    self.profile.stats.rating, rank_tier.title
                ),
            ),
            View::InGame => (
                "Game".to_string(),
                "Teslatron | Game",
                format!(
                    "{} · Arrows/Space · ENTER chat · P pause",
                    self.room.map_id.name()
                ),
            ),
        };
        self.doc.set_title(doc_title);

        let sound_on = self.sound.enabled;
        let in_game_cls = if self.view == View::InGame { "in-game-mode" } else { "" };

        self.root.set_inner_html(&format!(
            r##"
            <div class="desktop-stage">
              <div class="xp-window {in_game_cls}">
                <div class="xp-titlebar">
                  <div class="xp-title-left">
                    {logo}
                    <span class="xp-title-text">{win_title}</span>
                  </div>
                  <div class="xp-title-controls">
                    <button type="button" class="xp-win-btn" data-action="nav" data-val="title" title="Main Menu">_</button>
                    <button type="button" class="xp-win-btn" data-action="nav" data-val="lobby" title="Match Lobby">□</button>
                    <button type="button" class="xp-win-btn close" data-action="win-close" title="Back / Exit Match">×</button>
                  </div>
                </div>

                <div class="xp-body" id="xp-body"></div>

                <div class="xp-statusbar">
                  <div class="xp-status-left">
                    <span>Java Applet Window</span>
                  </div>
                  <div class="xp-status-right">
                    <span class="xp-status-pane">{status_right}</span>
                    <button type="button" class="xp-sfx-btn" id="xp-sfx-btn" data-action="toggle-sfx" title="Toggle Retro Web Audio SFX">
                      {spk} <span>{sfx_lbl}</span>
                    </button>
                  </div>
                </div>
              </div>
            </div>
            "##,
            in_game_cls = in_game_cls,
            logo = ROBOT_LOGO_SVG,
            win_title = escape_html(&win_title),
            spk = speaker_icon_svg(sound_on),
            sfx_lbl = if sound_on { "SFX: ON" } else { "SFX: OFF" },
            status_right = escape_html(&status_right),
        ));

        let body = self.doc.get_element_by_id("xp-body").unwrap();
        match self.view {
            View::Title => self.render_title_screen(&body),
            View::Lobby => self.render_lobby_screen(&body),
            View::Lab => self.render_lab_screen(&body),
            View::Manual => self.render_manual_screen(&body),
            View::About => self.render_about_screen(&body),
            View::InGame => self.render_ingame_screen(&body),
        }
    }

    // -------------------------------------------------------------------------
    // SCREEN 1: AUTHENTIC 2000s JAVA APPLET TITLE SCREEN
    // -------------------------------------------------------------------------
    fn render_title_screen(&mut self, body: &Element) {
        let suit = self.profile.suit_color();
        self.atlas.ensure_robot_set(&self.doc, &suit);
        let rating = self.profile.stats.rating;
        let wins = self.profile.stats.wins;
        let kos = self.profile.stats.eliminations;
        let tier = get_rank_tier(rating);
        let dark_bg = format!(
            "rgb({},{},{})",
            ((suit.primary[0] as f32) * 0.62) as u8,
            ((suit.primary[1] as f32) * 0.62) as u8,
            ((suit.primary[2] as f32) * 0.62) as u8,
        );

        body.set_inner_html(&format!(
            r##"
            <div class="title-applet-screen">
              <div class="title-banner-bar">
                <img src="./assets/images/classic-logo.svg" alt="TESLATRON" class="title-logo-img" />
                <div class="title-banner-meta">
                  <div><strong>Ninja Games Classic Arcade</strong> · Est. 2000</div>
                  <div>4 Classic Arenas · 35,937 Face Combos · 100% Rust/WASM</div>
                </div>
              </div>

              <div class="title-main-split">
                <div class="title-left-col">
                  <div class="title-menu-panel">
                    <div class="applet-panel-head"><span>Main Menu</span></div>
                    <div class="title-menu-body">
                      <button type="button" class="btn-arcade-primary" data-action="nav" data-val="lobby">
                        PLAY ARENA &raquo;
                      </button>
                      <button type="button" class="btn-arcade-green" data-action="quick-match">
                        QUICK 4P MATCH &raquo;
                      </button>
                      <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="lab">
                        CHARACTER LAB
                      </button>
                      <div class="title-menu-row">
                        <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="manual">HOW TO PLAY</button>
                        <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="about">HALL OF FAME</button>
                      </div>
                    </div>
                  </div>

                  <div class="title-id-wrap">
                    <div class="applet-panel-head"><span>Pilot Card</span><span class="head-sub">{rating} pts</span></div>
                    <div class="title-id-inner">
                      <div class="title-id-card" style="background:{dark_bg};">
                        <div class="title-id-name">
                          <span>{pname}</span>
                          <span class="rank-pill" style="background:{rcol};">{rank}</span>
                        </div>
                        <div class="title-id-body">
                          <canvas class="title-id-face" id="title-face-canvas" width="58" height="78"></canvas>
                          <canvas class="title-id-robot" id="title-robot-canvas" width="64" height="92"></canvas>
                        </div>
                      </div>
                      <div class="title-rank-strip">
                        <span><strong>{wins}</strong> Wins · <strong>{kos}</strong> KOs</span>
                        <button type="button" class="btn-mini" data-action="nav" data-val="lab">Edit &raquo;</button>
                      </div>
                    </div>
                  </div>
                </div>

                <div class="title-demo-panel">
                  <div class="applet-panel-head">
                    <span>Live Arena Preview (Standard)</span>
                    <button type="button" class="btn-mini" id="demo-pause-btn" data-action="toggle-demo-pause" style="padding:0 6px; font-size:10px;">Pause</button>
                  </div>
                  <div class="title-demo-stage">
                    <canvas class="title-demo-canvas" id="title-bg-canvas" width="715" height="605"></canvas>
                  </div>
                </div>
              </div>

              <div class="title-controls-bar">
                <span><strong>Controls:</strong> Arrows / WASD Move &nbsp;|&nbsp; Space: Plant Bomb &nbsp;|&nbsp; Enter: Speech Bubble &nbsp;|&nbsp; P / Esc: Pause</span>
                <span>Target: <strong>Tesla God</strong> (2250+ pts)</span>
              </div>
            </div>
            "##,
            dark_bg = dark_bg,
            pname = escape_html(&self.profile.name),
            rcol = tier.color,
            rank = escape_html(tier.title),
            rating = rating,
            wins = wins,
            kos = kos,
        ));

        if let Some(fc) = self
            .doc
            .get_element_by_id("title-face-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        {
            self.atlas.render_face(&self.doc, &self.profile.face, &fc, false);
        }
        if let Some(rc) = self
            .doc
            .get_element_by_id("title-robot-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        {
            if let Some(set) = self.atlas.get_robot_set(suit.primary) {
                draw_canvas_fit(&rc, &set.victory[1]);
            }
        }

        self.demo_paused = false;
        self.demo_canvas = self
            .doc
            .get_element_by_id("title-bg-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok());
        self.demo_game = Some(Game::new_demo());
    }

    // -------------------------------------------------------------------------
    // SCREEN 2: REIMAGINED CLASSIC APPLET LOBBY & MAP ROOM
    // -------------------------------------------------------------------------
    fn render_lobby_screen(&mut self, body: &Element) {
        let has_open = self.room.seats.len() < self.room.max_players;
        let has_p2 = self.room.seats.iter().any(|s| s.local_player_index == Some(1));
        let can_start = self.room.seats.len() >= 2;

        let mut seats_html = String::new();
        for i in 0..self.room.max_players {
            if let Some(seat) = self.room.seats.get(i) {
                let dark_bg = format!(
                    "rgb({},{},{})",
                    ((seat.suit.primary[0] as f32) * 0.58) as u8,
                    ((seat.suit.primary[1] as f32) * 0.58) as u8,
                    ((seat.suit.primary[2] as f32) * 0.58) as u8,
                );
                let role_txt = if seat.is_host {
                    "You · Host (Arrows + Space)"
                } else if seat.local_player_index == Some(1) {
                    "Local Player 2 (WASD + Shift/E)"
                } else {
                    match seat.difficulty {
                        Difficulty::Classic => "CPU · Classic AI",
                        Difficulty::Smart => "CPU · Smart AI",
                        Difficulty::Ruthless => "CPU · Ruthless AI",
                    }
                };
                let (face_attr, right_btns) = if seat.is_host {
                    (
                        "".to_string(),
                        r#"<button type="button" class="btn-mini" data-action="nav" data-val="lab">edit</button>"#.to_string(),
                    )
                } else {
                    (
                        format!(
                            r#"clickable" data-action="lobby-cycle-face" data-val="{i}" title="Click to shuffle face"#
                        ),
                        format!(
                            r#"<button type="button" class="lobby-suit-btn" style="background:{hex};" data-action="lobby-cycle-suit" data-val="{i}" title="Cycle suit color"></button>
                               <button type="button" class="btn-mini danger" data-action="lobby-remove-seat" data-val="{sid}">kick</button>"#,
                            hex = escape_html(&seat.suit.hex),
                            i = i,
                            sid = seat.id,
                        ),
                    )
                };
                seats_html.push_str(&format!(
                    r#"<div class="lobby-seat-row" style="background:{bg};">
                      <canvas class="lobby-seat-face {face_attr}" data-seat-idx="{i}" width="58" height="78"></canvas>
                      <div class="lobby-seat-info">
                        <div class="lobby-seat-nameplate">{name}</div>
                        <div class="lobby-seat-meta">{role}</div>
                      </div>
                      {btn}
                    </div>"#,
                    bg = dark_bg,
                    face_attr = face_attr,
                    i = i,
                    name = escape_html(&seat.name),
                    role = role_txt,
                    btn = right_btns,
                ));
            } else {
                seats_html.push_str(&format!(
                    r#"<div class="lobby-seat-row open">
                      <canvas class="lobby-seat-face" data-open-seat="true" width="58" height="78"></canvas>
                      <div class="lobby-seat-info">
                        <div class="lobby-seat-meta">Seat {} — Open</div>
                      </div>
                      <button type="button" class="btn-mini" data-action="lobby-add-bot">+ Bot</button>
                    </div>"#,
                    i + 1
                ));
            }
        }

        let mut map_cards = String::new();
        for m in MapId::ALL {
            map_cards.push_str(&format!(
                r#"<button type="button" class="map-card-btn {sel}" data-action="lobby-set-map" data-val="{slug}">
                  <canvas class="map-card-canvas" data-preview-map="{slug}" width="195" height="165"></canvas>
                  <span class="map-card-name">{name}</span>
                </button>"#,
                sel = if self.room.map_id == m { "selected" } else { "" },
                slug = m.slug(),
                name = escape_html(m.name()),
            ));
        }

        let mut max_btns = String::new();
        for n in 2..=5 {
            max_btns.push_str(&format!(
                r#"<button type="button" class="seg-btn {sel}" data-action="lobby-set-max" data-val="{n}">{n}</button>"#,
                sel = if self.room.max_players == n { "selected" } else { "" },
                n = n,
            ));
        }

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Match Lobby · <span style="color:var(--action-red);">{map_name}</span></h2>
                <div style="display:flex; gap:6px;">
                  {fill_btn}
                  {p2_btn}
                </div>
              </div>

              <div class="lobby-grid">
                <div class="lobby-left-col">
                  <div class="applet-panel">
                    <div class="applet-panel-head"><span>Room Settings</span></div>
                    <div class="applet-panel-body">
                      <div class="lobby-settings-grid">
                        <div>
                          <span class="field-label">Max Players</span>
                          <div class="seg-btn-row">{max_btns}</div>
                        </div>
                        <div>
                          <span class="field-label">Bot AI</span>
                          <div class="seg-btn-row">
                            <button type="button" class="seg-btn {dc}" data-action="lobby-set-diff" data-val="classic">Classic</button>
                            <button type="button" class="seg-btn {ds}" data-action="lobby-set-diff" data-val="smart">Smart</button>
                            <button type="button" class="seg-btn {dr}" data-action="lobby-set-diff" data-val="ruthless">Ruthless</button>
                          </div>
                        </div>
                        <div>
                          <span class="field-label">Match Timer</span>
                          <div class="seg-btn-row">
                            <button type="button" class="seg-btn {t4}" data-action="lobby-set-timer" data-val="4">4:00</button>
                            <button type="button" class="seg-btn {t20}" data-action="lobby-set-timer" data-val="20">20:00 Classic</button>
                          </div>
                        </div>
                        <div style="display:flex; align-items:flex-end;">
                          <label style="display:flex; align-items:center; gap:6px; font-size:11.5px; font-weight:700; cursor:pointer; padding-bottom:4px;">
                            <input type="checkbox" id="lobby-sd-chk" {sd} style="accent-color:var(--action-red);" />
                            Sudden Death (0:30)
                          </label>
                        </div>
                      </div>
                    </div>
                  </div>

                  <div class="applet-panel" style="flex:1;">
                    <div class="applet-panel-head">
                      <span>Players ({cur}/{max})</span>
                      <span class="head-sub">Click bot face/color to edit</span>
                    </div>
                    <div class="applet-panel-body">
                      <div class="lobby-seats-list">{seats_html}</div>
                    </div>
                  </div>
                </div>

                <div class="lobby-right-col">
                  <div class="applet-panel">
                    <div class="applet-panel-head">
                      <span>Select Classic Map</span>
                      <span class="head-sub">{map_desc}</span>
                    </div>
                    <div class="applet-panel-body">
                      <div class="map-grid-2x2">{map_cards}</div>
                    </div>
                  </div>

                  <div class="applet-panel" style="flex:1;">
                    <div class="applet-panel-head"><span>Room Chat</span></div>
                    <div class="lobby-chat-box" id="lobby-chat-messages"></div>
                    <form class="lobby-chat-form" id="lobby-chat-form">
                      <input type="text" class="text-input" id="lobby-chat-input" placeholder="Say hello..." maxlength="120" autocomplete="off" />
                      <button type="submit" class="btn-mini">Send</button>
                    </form>
                  </div>
                </div>
              </div>

              <div class="lobby-footer-bar">
                <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="title">&laquo; Title Screen</button>
                <button type="button" class="btn-arcade-primary" data-action="start-match" {dis}>START GAME &raquo;</button>
              </div>
            </div>
            "##,
            map_name = escape_html(self.room.map_id.name()),
            fill_btn = if has_open {
                r#"<button type="button" class="btn-mini" data-action="lobby-fill-bots">+ Fill Bots</button>"#
            } else {
                ""
            },
            p2_btn = if has_open && !has_p2 {
                r#"<button type="button" class="btn-mini" data-action="lobby-add-p2">+ Local P2 (WASD)</button>"#
            } else {
                ""
            },
            max_btns = max_btns,
            dc = if self.room.difficulty == Difficulty::Classic { "selected" } else { "" },
            ds = if self.room.difficulty == Difficulty::Smart { "selected" } else { "" },
            dr = if self.room.difficulty == Difficulty::Ruthless { "selected" } else { "" },
            t4 = if self.room.duration_mins == 4 { "selected" } else { "" },
            t20 = if self.room.duration_mins == 20 { "selected" } else { "" },
            sd = if self.room.sudden_death { "checked" } else { "" },
            cur = self.room.seats.len(),
            max = self.room.max_players,
            seats_html = seats_html,
            map_desc = escape_html(self.room.map_id.description()),
            map_cards = map_cards,
            dis = if can_start { "" } else { "disabled" },
        ));

        if let Ok(nodes) = body.query_selector_all("[data-seat-idx]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    if let Ok(idx) = c.get_attribute("data-seat-idx").unwrap_or_default().parse::<usize>() {
                        if let Some(seat) = self.room.seats.get(idx) {
                            self.atlas.render_face(&self.doc, &seat.face, &c, false);
                        }
                    }
                }
            }
        }
        if let Ok(nodes) = body.query_selector_all("[data-open-seat]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    draw_canvas_fit(&c, &self.atlas.open_seat_avatar);
                }
            }
        }
        if let Ok(nodes) = body.query_selector_all("[data-preview-map]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    let slug = c.get_attribute("data-preview-map").unwrap_or_default();
                    render_map_preview(&c, MapId::from_slug(&slug), &self.atlas);
                }
            }
        }
        self.sync_lobby_chat_dom();
    }

    fn sync_lobby_chat_dom(&self) {
        let Some(el) = self.doc.get_element_by_id("lobby-chat-messages") else {
            return;
        };
        let mut html = String::new();
        for m in &self.room.chat {
            if m.is_system {
                html.push_str(&format!(
                    r#"<div class="chat-row"><span style="color:#4b473e;">{}</span><span class="chat-time">{}</span></div>"#,
                    escape_html(&m.text),
                    escape_html(&m.time)
                ));
            } else {
                html.push_str(&format!(
                    r#"<div class="chat-row"><span><strong>{}:</strong> {}</span><span class="chat-time">{}</span></div>"#,
                    escape_html(m.author.as_deref().unwrap_or("Player")),
                    escape_html(&m.text),
                    escape_html(&m.time)
                ));
            }
        }
        el.set_inner_html(&html);
        el.set_scroll_top(el.scroll_height());
    }

    // -------------------------------------------------------------------------
    // SCREEN 3: CHARACTER LAB (3-PART FACE SLICER + LIVE RGB SUIT PAINT BAY)
    // -------------------------------------------------------------------------
    fn render_lab_screen(&mut self, body: &Element) {
        if self.lab_draft.is_none() {
            self.lab_draft = Some(LabDraft {
                name: self.profile.name.clone(),
                suit_hex: self.profile.suit_hex.clone(),
                face: self.profile.face,
            });
        }
        let draft = self.lab_draft.as_ref().unwrap();

        let suit_swatches: String = SUIT_PRESETS
            .iter()
            .map(|(lbl, hex)| {
                format!(
                    r#"<button type="button" class="swatch-btn {sel}" style="background:{hex};" title="{lbl}" data-action="lab-suit" data-val="{hex}"></button>"#,
                    sel = if draft.suit_hex.eq_ignore_ascii_case(hex) { "selected" } else { "" },
                )
            })
            .collect();

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Character Lab · Face Slicer &amp; Suit Paint</h2>
                <button type="button" class="btn-mini" data-action="lab-random-all">Randomize All</button>
              </div>

              <div class="lab-grid">
                <div class="lab-stage">
                  <canvas class="lab-face-big" id="lab-face-canvas" width="116" height="156"></canvas>
                  <div class="lab-pedestal">
                    <canvas id="lab-rb-left" width="54" height="92" style="width:40px; height:68px;"></canvas>
                    <canvas id="lab-rb-down" width="62" height="92" style="width:46px; height:68px;"></canvas>
                    <canvas id="lab-rb-right" width="54" height="92" style="width:40px; height:68px;"></canvas>
                    <canvas id="lab-rb-win" width="64" height="92" style="width:48px; height:68px;"></canvas>
                  </div>
                  <div style="font-size:11px; color:#4b473e; text-align:center;">
                    Live RGB suit recoloring across all 4 directions &amp; victory pose
                  </div>
                </div>

                <div class="applet-panel">
                  <div class="applet-panel-head"><span>Pilot Identity &amp; Customization</span></div>
                  <div class="applet-panel-body" style="display:flex; flex-direction:column; gap:14px;">
                    <div>
                      <label class="field-label" for="lab-name-input">Pilot Callsign</label>
                      <input type="text" id="lab-name-input" class="text-input" maxlength="20" value="{name}" />
                    </div>

                    <div>
                      <span class="field-label">Robot Suit Color (Presets or Custom RGB)</span>
                      <div class="swatch-row">
                        {suits}
                        <label class="custom-color-wrap" title="Pick any custom RGB color">
                          <input type="color" id="lab-color-picker" class="custom-color-input" value="{suit_hex}" />
                          <span>custom</span>
                        </label>
                      </div>
                    </div>

                    <div>
                      <span class="field-label">Mix &amp; Match Classic Face Parts (35,937 Combos)</span>
                      <div class="face-stepper-row">
                        <span class="face-stepper-label">Hair / Hat</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="top:-1">&lsaquo;</button>
                        <span class="face-stepper-val">{top_n} / {fc}</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="top:+1">&rsaquo;</button>
                      </div>
                      <div class="face-stepper-row">
                        <span class="face-stepper-label">Eyes / Shades</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="mid:-1">&lsaquo;</button>
                        <span class="face-stepper-val">{mid_n} / {fc}</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="mid:+1">&rsaquo;</button>
                      </div>
                      <div class="face-stepper-row">
                        <span class="face-stepper-label">Mouth / Shirt</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="bot:-1">&lsaquo;</button>
                        <span class="face-stepper-val">{bot_n} / {fc}</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="bot:+1">&rsaquo;</button>
                      </div>
                      <div style="display:flex; gap:8px; margin-top:8px;">
                        <button type="button" class="btn-mini" data-action="lab-match-face">Match Full Face</button>
                        <button type="button" class="btn-mini" data-action="lab-random-face">Shuffle Parts</button>
                      </div>
                    </div>
                  </div>
                </div>
              </div>

              <div class="lobby-footer-bar">
                <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="title">&laquo; Cancel</button>
                <button type="button" class="btn-arcade-primary" data-action="lab-save">Save Pilot &raquo;</button>
              </div>
            </div>
            "##,
            name = escape_html(&draft.name),
            suits = suit_swatches,
            suit_hex = escape_html(&draft.suit_hex),
            top_n = (draft.face.top % FACE_COUNT) + 1,
            mid_n = (draft.face.mid % FACE_COUNT) + 1,
            bot_n = (draft.face.bot % FACE_COUNT) + 1,
            fc = FACE_COUNT,
        ));

        self.paint_lab_previews();
    }

    fn paint_lab_previews(&mut self) {
        let Some(ref draft) = self.lab_draft else { return };
        let face = draft.face;
        let suit = SuitColor::from_hex(&draft.suit_hex, "Custom");
        self.atlas.ensure_robot_set(&self.doc, &suit);

        if let Some(fc) = self
            .doc
            .get_element_by_id("lab-face-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        {
            self.atlas.render_face(&self.doc, &face, &fc, false);
        }
        self.paint_lab_robots();
    }

    fn paint_lab_robots(&mut self) {
        let Some(ref draft) = self.lab_draft else { return };
        let suit = SuitColor::from_hex(&draft.suit_hex, "Custom");
        self.atlas.ensure_robot_set(&self.doc, &suit);

        let step = (self.lab_anim_elapsed * 6.5) as usize;
        const WALK_SEQ: [usize; 6] = [0, 1, 2, 3, 2, 1];
        let wf = WALK_SEQ[step % WALK_SEQ.len()];
        let vf = step % 2;

        if let Some(set) = self.atlas.get_robot_set(suit.primary) {
            for (id, src) in [
                ("lab-rb-left", set.walk_frame(Direction::Left, wf)),
                ("lab-rb-down", set.walk_frame(Direction::Down, wf)),
                ("lab-rb-right", set.walk_frame(Direction::Right, wf)),
                ("lab-rb-win", &set.victory[vf]),
            ] {
                if let Some(c) = self
                    .doc
                    .get_element_by_id(id)
                    .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
                {
                    draw_canvas_fit(&c, src);
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // SCREEN 4: HOW TO PLAY MANUAL
    // -------------------------------------------------------------------------
    fn render_manual_screen(&self, body: &Element) {
        body.set_inner_html(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Arcade Manual · How to Play Teslatron</h2>
                <button type="button" class="btn-mini" data-action="nav" data-val="lobby">Go to Lobby &raquo;</button>
              </div>

              <div class="manual-grid">
                <div class="applet-panel">
                  <div class="applet-panel-head"><span>Controls</span></div>
                  <div class="applet-panel-body" style="display:flex; flex-direction:column; gap:10px;">
                    <div style="display:flex; justify-content:space-between; align-items:center;">
                      <strong>Move Robot (P1)</strong>
                      <span><span class="keycap">↑</span> <span class="keycap">←</span> <span class="keycap">↓</span> <span class="keycap">→</span></span>
                    </div>
                    <div style="display:flex; justify-content:space-between; align-items:center;">
                      <strong>Plant Tesla Bomb (P1)</strong>
                      <span class="keycap" style="min-width:86px;">Space</span>
                    </div>
                    <div style="display:flex; justify-content:space-between; align-items:center;">
                      <strong>In-Game Speech Bubble</strong>
                      <span class="keycap" style="min-width:86px;">Enter</span>
                    </div>
                    <div style="display:flex; justify-content:space-between; align-items:center;">
                      <strong>Pause / Resume Match</strong>
                      <span><span class="keycap">P</span> / <span class="keycap">Esc</span></span>
                    </div>
                    <div style="display:flex; justify-content:space-between; align-items:center; padding-top:6px; border-top:1px solid #e5dfd0;">
                      <strong>Local Player 2 (when added)</strong>
                      <span><span class="keycap">WASD</span> + <span class="keycap">Shift</span></span>
                    </div>
                  </div>
                </div>

                <div class="applet-panel">
                  <div class="applet-panel-head"><span>Power-Ups</span></div>
                  <div class="applet-panel-body">
                    <div class="powerup-manual-list">
                      <div class="powerup-manual-card">
                        <canvas class="manual-pu" data-pu="bomb" width="33" height="32"></canvas>
                        <div><strong>Extra Bomb</strong><div style="font-size:11px; color:#555;">Plant more bombs at once (max 7).</div></div>
                      </div>
                      <div class="powerup-manual-card">
                        <canvas class="manual-pu" data-pu="lightning" width="33" height="32"></canvas>
                        <div><strong>Longer Blasts</strong><div style="font-size:11px; color:#555;">Extends electric beam range (max 7).</div></div>
                      </div>
                      <div class="powerup-manual-card">
                        <canvas class="manual-pu" data-pu="boot" width="33" height="32"></canvas>
                        <div><strong>Speed Boost</strong><div style="font-size:11px; color:#555;">Faster movement &amp; tighter dodges.</div></div>
                      </div>
                      <div class="powerup-manual-card">
                        <canvas class="manual-pu" data-pu="heart" width="33" height="32"></canvas>
                        <div><strong>Extra Life</strong><div style="font-size:11px; color:#555;">Adds +1 red heart (max 7).</div></div>
                      </div>
                    </div>
                  </div>
                </div>
              </div>

              <div class="applet-panel">
                <div class="applet-panel-head"><span>Pro Tips</span></div>
                <div class="applet-panel-body" style="font-size:12px; color:#2b2923; display:flex; flex-direction:column; gap:5px;">
                  <div>• Blast sparkling blue energy blocks to open paths and uncover hidden power-ups.</div>
                  <div>• Bombs trigger instant <strong>chain reactions</strong> when hit by another explosion — use chains to trap opponents!</div>
                  <div>• Win matches on Classic, Smart, or Ruthless AI to climb the Arena Rating ladder all the way to <strong>Tesla God</strong>!</div>
                </div>
              </div>

              <div class="lobby-footer-bar">
                <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="title">&laquo; Title Screen</button>
                <button type="button" class="btn-arcade-primary" data-action="quick-match">Quick 4P Match &raquo;</button>
              </div>
            </div>
            "##,
        );

        if let Ok(nodes) = body.query_selector_all(".manual-pu") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    let kind = match c.get_attribute("data-pu").unwrap_or_default().as_str() {
                        "bomb" => PowerUpType::Bomb,
                        "boot" => PowerUpType::Boot,
                        "heart" => PowerUpType::Heart,
                        _ => PowerUpType::Lightning,
                    };
                    draw_canvas_fit(&c, self.atlas.powerup_sprite(kind, 0));
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // SCREEN 5: GLOBALFUN-STYLE HALL OF FAME & TESLA GOD RANK LADDER
    // -------------------------------------------------------------------------
    fn render_about_screen(&self, body: &Element) {
        let s = &self.profile.stats;
        let cur_tier = get_rank_tier(s.rating);
        let next_tier = next_rank_tier(s.rating);

        struct BoardRow {
            name: String,
            rating: i32,
            wins: u32,
            kos: u32,
            suit_hex: String,
            face: FaceConfig,
            is_you: bool,
        }

        let mut rows: Vec<BoardRow> = CLASSIC_LEGENDS
            .iter()
            .map(|l| BoardRow {
                name: l.name.to_string(),
                rating: l.rating,
                wins: l.wins,
                kos: l.kos,
                suit_hex: l.suit_hex.to_string(),
                face: FaceConfig {
                    top: l.face.0,
                    mid: l.face.1,
                    bot: l.face.2,
                },
                is_you: false,
            })
            .collect();

        rows.push(BoardRow {
            name: self.profile.name.clone(),
            rating: s.rating,
            wins: s.wins,
            kos: s.eliminations,
            suit_hex: self.profile.suit_hex.clone(),
            face: self.profile.face,
            is_you: true,
        });
        rows.sort_by(|a, b| b.rating.cmp(&a.rating).then(b.wins.cmp(&a.wins)));

        let mut rows_html = String::new();
        for (idx, r) in rows.iter().enumerate() {
            let tier = get_rank_tier(r.rating);
            let cls = if r.is_you { "hof-row-you" } else { "" };
            let badge = if r.is_you {
                r#" <span style="color:var(--action-red); font-size:10px;">(YOU)</span>"#
            } else {
                ""
            };
            rows_html.push_str(&format!(
                r#"<tr class="{cls}">
                  <td><strong>#{pos}</strong></td>
                  <td>
                    <div class="hof-pilot-cell">
                      <canvas class="hof-face" data-hof-idx="{idx}" width="58" height="78"></canvas>
                      <span class="hof-suit-pip" style="background:{hex};"></span>
                      <span>{name}{badge}</span>
                    </div>
                  </td>
                  <td><span class="rank-pill" style="background:{rcol};">{rank}</span></td>
                  <td><strong>{rating}</strong></td>
                  <td>{wins}W / {kos}</td>
                </tr>"#,
                cls = cls,
                pos = idx + 1,
                idx = idx,
                hex = escape_html(&r.suit_hex),
                name = escape_html(&r.name),
                badge = badge,
                rcol = tier.color,
                rank = escape_html(tier.title),
                rating = r.rating,
                wins = r.wins,
                kos = r.kos,
            ));
        }

        let mut ladder_html = String::new();
        for tier in RANK_TIERS.iter().rev() {
            let is_cur = tier.title == cur_tier.title;
            let cls = if is_cur { "current" } else { "" };
            let req = if tier.min_rating == 0 {
                "Start".to_string()
            } else {
                format!("{}+ pts", tier.min_rating)
            };
            ladder_html.push_str(&format!(
                r#"<div class="rank-ladder-row {cls}">
                  <span class="rank-pill" style="background:{col};">{title}</span>
                  <span>{req}</span>
                </div>"#,
                cls = cls,
                col = tier.color,
                title = escape_html(tier.title),
                req = req,
            ));
        }

        let progress_html = if let Some(nt) = next_tier {
            let span = (nt.min_rating - cur_tier.min_rating).max(1) as f64;
            let pct = (((s.rating - cur_tier.min_rating) as f64 / span) * 100.0).clamp(4.0, 100.0);
            format!(
                r#"<div class="rank-progress-wrap">
                  <div style="display:flex; justify-content:space-between;">
                    <span>Next: <strong>{nt_title}</strong></span>
                    <span>{rem} pts to go</span>
                  </div>
                  <div class="rank-progress-track">
                    <div class="rank-progress-fill" style="width:{pct:.0}%;"></div>
                  </div>
                </div>"#,
                nt_title = escape_html(nt.title),
                rem = (nt.min_rating - s.rating).max(0),
                pct = pct,
            )
        } else {
            r#"<div class="rank-progress-wrap"><strong>★ Maximum Rank Achieved — You are a Tesla God!</strong></div>"#.to_string()
        };

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Hall of Fame &amp; Arena Rankings</h2>
                <span style="display:flex; align-items:center; gap:8px; font-size:12px; font-weight:700;">
                  <span class="rank-pill" style="background:{cur_col};">{cur_title}</span>
                  <span>{rating} pts · Best Streak: {streak}W</span>
                </span>
              </div>

              <div class="hof-grid">
                <div class="applet-panel">
                  <div class="applet-panel-head">
                    <span>Classic Legends &amp; Your Standing</span>
                    <span class="head-sub">GlobalFun Era Tribute</span>
                  </div>
                  <div class="hof-table-wrap">
                    <table class="hof-table">
                      <thead>
                        <tr><th>#</th><th>Pilot</th><th>Rank</th><th>Rating</th><th>W / KO</th></tr>
                      </thead>
                      <tbody>{rows_html}</tbody>
                    </table>
                  </div>
                </div>

                <div style="display:flex; flex-direction:column; gap:10px;">
                  <div class="applet-panel">
                    <div class="applet-panel-head"><span>Rank Ladder (to Tesla God)</span></div>
                    <div class="applet-panel-body">
                      <div class="rank-ladder-list">{ladder_html}</div>
                      {progress_html}
                    </div>
                  </div>

                  <div class="applet-panel">
                    <div class="applet-panel-head"><span>Ninja Games History (1999)</span></div>
                    <div class="applet-panel-body" style="font-size:11.5px; line-height:1.45; color:#2b2923;">
                      Created in Gothenburg, Sweden by <strong>Maciek Drejak</strong> &amp; <strong>Jesper “Duffe” Skoog</strong>
                      for Aftonbladet, Blip.se, and GlobalFun — rebuilt here in <strong>100% pure Rust + WebAssembly</strong>.
                    </div>
                  </div>
                </div>
              </div>

              <div class="lobby-footer-bar">
                <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="title">&laquo; Title Screen</button>
                <button type="button" class="btn-arcade-primary" data-action="nav" data-val="lobby">Enter Match Lobby &raquo;</button>
              </div>
            </div>
            "##,
            cur_col = cur_tier.color,
            cur_title = escape_html(cur_tier.title),
            rating = s.rating,
            streak = s.best_streak,
            rows_html = rows_html,
            ladder_html = ladder_html,
            progress_html = progress_html,
        ));

        if let Ok(nodes) = body.query_selector_all("[data-hof-idx]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    if let Ok(idx) = c.get_attribute("data-hof-idx").unwrap_or_default().parse::<usize>() {
                        if let Some(r) = rows.get(idx) {
                            self.atlas.render_face(&self.doc, &r.face, &c, false);
                        }
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // SCREEN 6: 1:1 AUTHENTIC IN-GAME APPLET WINDOW (EXACT MATCH TO image.png!)
    // -------------------------------------------------------------------------
    fn render_ingame_screen(&mut self, body: &Element) {
        body.set_inner_html(&format!(
            r##"
            <div class="ingame-layout">
              <aside class="ingame-sidebar" id="ingame-sidebar"></aside>

              <div class="ingame-arena-wrap">
                <canvas
                  class="ingame-arena-canvas"
                  id="match-arena-canvas"
                  width="{gw}"
                  height="{gh}"
                  role="application"
                  aria-label="Teslatron Arena"
                ></canvas>

                <form class="inline-chat-bar" id="inline-chat-form">
                  <span class="inline-chat-prompt">Chat &gt;</span>
                  <input type="text" class="inline-chat-input" id="inline-chat-input" placeholder="Type message and press ENTER (ESC to cancel)..." maxlength="60" autocomplete="off" />
                  <button type="submit" class="btn-mini">Send</button>
                </form>

                <div class="ingame-pause-actions" id="ingame-pause-actions">
                  <button type="button" class="btn-arcade-primary" data-action="toggle-pause">Resume &raquo;</button>
                  <button type="button" class="btn-arcade-secondary" data-action="rematch">Restart</button>
                  <button type="button" class="btn-arcade-secondary" data-action="exit-to-lobby">Back to Lobby</button>
                </div>

                <div class="ingame-end-actions" id="ingame-end-actions">
                  <button type="button" class="btn-arcade-secondary" data-action="say-gg">Say GG!</button>
                  <button type="button" class="btn-arcade-primary" data-action="rematch">Rematch &raquo;</button>
                  <button type="button" class="btn-arcade-secondary" data-action="exit-to-lobby">Back to Lobby</button>
                </div>
              </div>
            </div>
            "##,
            gw = GAME_WIDTH,
            gh = GAME_HEIGHT,
        ));

        self.match_canvas = self
            .doc
            .get_element_by_id("match-arena-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok());
        self.build_match_roster_dom();
        self.update_match_roster_dom();
    }

    fn build_match_roster_dom(&mut self) {
        self.roster_dom.clear();
        let (Some(ref game), Some(container)) =
            (&self.active_match, self.doc.get_element_by_id("ingame-sidebar"))
        else {
            return;
        };
        container.set_inner_html("");

        for p in &game.players {
            let card = self.doc.create_element("div").unwrap();
            card.set_class_name("classic-roster-card");
            // Deep rich suit fill matching the original Java Applet screenshot (posion blue / 3DU4RDO crimson)
            let dark_bg = format!(
                "rgb({},{},{})",
                ((p.suit.primary[0] as f32) * 0.62) as u8,
                ((p.suit.primary[1] as f32) * 0.62) as u8,
                ((p.suit.primary[2] as f32) * 0.62) as u8,
            );
            let _ = card.set_attribute("style", &format!("background:{dark_bg};"));

            let make_meter = |key: &str| -> String {
                let mut segs = String::new();
                for lvl in (1..=MAX_BOMBS).rev() {
                    segs.push_str(&format!(
                        r#"<div class="meter-seg" data-meter="{key}" data-level="{lvl}"></div>"#
                    ));
                }
                format!(
                    r#"<div class="meter-col"><div class="meter-bars">{segs}</div><canvas class="meter-icon-canvas" data-icon="{key}" width="16" height="16"></canvas></div>"#
                )
            };

            card.set_inner_html(&format!(
                r#"<div class="classic-name-bar">{name}</div>
                   <div class="classic-card-inner">
                     <canvas class="classic-face-canvas" width="58" height="78"></canvas>
                     <div class="classic-meters">{b}{l}{h}</div>
                   </div>"#,
                name = escape_html(&p.name),
                b = make_meter("bomb"),
                l = make_meter("lightning"),
                h = make_meter("heart"),
            ));

            let av_canvas: HtmlCanvasElement = card
                .query_selector(".classic-face-canvas")
                .unwrap()
                .unwrap()
                .dyn_into()
                .unwrap();
            self.atlas.render_face(&self.doc, &p.face, &av_canvas, false);

            if let Ok(icons) = card.query_selector_all(".meter-icon-canvas") {
                for i in 0..icons.length() {
                    if let Some(el) = icons.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                        let key = el.get_attribute("data-icon").unwrap_or_default();
                        let src = match key.as_str() {
                            "bomb" => &self.atlas.mini_bomb,
                            "lightning" => &self.atlas.mini_lightning,
                            _ => &self.atlas.mini_heart,
                        };
                        draw_canvas_centered(&el, src);
                    }
                }
            }

            let _ = container.append_child(&card);
            self.roster_dom.push(RosterItemDom {
                player_id: p.id,
                card,
                avatar_canvas: av_canvas,
                was_alive: true,
            });
        }
    }

    fn update_match_roster_dom(&mut self) {
        let Some(ref game) = self.active_match else { return };
        for item in &mut self.roster_dom {
            let Some(p) = game.players.iter().find(|pl| pl.id == item.player_id) else {
                continue;
            };
            if !p.alive && item.was_alive {
                item.was_alive = false;
                let _ = item.card.class_list().add_1("dead");
                self.atlas.render_face(&self.doc, &p.face, &item.avatar_canvas, true);
            }
            if let Ok(segs) = item.card.query_selector_all(".meter-seg") {
                for i in 0..segs.length() {
                    if let Some(seg) = segs.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                        let key = seg.get_attribute("data-meter").unwrap_or_default();
                        let lvl: u8 = seg
                            .get_attribute("data-level")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0);
                        let val = if !p.alive {
                            0
                        } else {
                            match key.as_str() {
                                "bomb" => p.max_bombs,
                                "lightning" => p.bomb_range,
                                _ => p.lives,
                            }
                        };
                        let _ = seg.class_list().toggle_with_force("filled", lvl <= val);
                    }
                }
            }
        }
    }
}

fn draw_canvas_fit(target: &HtmlCanvasElement, src: &HtmlCanvasElement) {
    if let Ok(Some(ctx_obj)) = target.get_context("2d") {
        let ctx: web_sys::CanvasRenderingContext2d = ctx_obj.dyn_into().unwrap();
        ctx.set_image_smoothing_enabled(false);
        let tw = target.width() as f64;
        let th = target.height() as f64;
        ctx.clear_rect(0.0, 0.0, tw, th);
        let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(src, 0.0, 0.0, tw, th);
    }
}

fn draw_canvas_centered(target: &HtmlCanvasElement, src: &HtmlCanvasElement) {
    if let Ok(Some(ctx_obj)) = target.get_context("2d") {
        let ctx: web_sys::CanvasRenderingContext2d = ctx_obj.dyn_into().unwrap();
        ctx.set_image_smoothing_enabled(false);
        let tw = target.width() as f64;
        let th = target.height() as f64;
        let sw = src.width() as f64;
        let sh = src.height() as f64;
        let scale = (tw / sw).min(th / sh);
        let dw = sw * scale;
        let dh = sh * scale;
        ctx.clear_rect(0.0, 0.0, tw, th);
        let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            src,
            (tw - dw) * 0.5,
            (th - dh) * 0.5,
            dw,
            dh,
        );
    }
}

fn is_typing_target(ev: &KeyboardEvent) -> bool {
    let Some(el) = ev.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) else {
        return false;
    };
    let tag = el.tag_name();
    matches!(tag.as_str(), "INPUT" | "TEXTAREA" | "SELECT") || el.is_content_editable()
}

fn now_time_string() -> String {
    let d = js_sys::Date::new_0();
    let h24 = d.get_hours();
    let m = d.get_minutes();
    let ampm = if h24 >= 12 { "PM" } else { "AM" };
    let h12 = match h24 % 12 {
        0 => 12,
        v => v,
    };
    format!("{h12}:{m:02} {ampm}")
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
