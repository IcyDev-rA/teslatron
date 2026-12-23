use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{
    Document, Element, Event, HtmlCanvasElement, HtmlElement, HtmlInputElement, HtmlSelectElement,
    KeyboardEvent, MouseEvent, Window,
};

use crate::artwork::{speaker_icon_svg, PLAY_BANNER_SVG, ROBOT_LOGO_SVG};
use crate::config::{
    bot_face_preset, default_seat_suit, get_rank_title, Difficulty, Direction, FaceConfig,
    PowerUpType, SuitColor, FACE_COUNT, GAME_HEIGHT, GAME_WIDTH, MAX_BOMBS, SUIT_PRESETS,
};
use crate::entities::SeatConfig;
use crate::game::{Game, GameEvent, PlayerInputState};
use crate::input::InputState;
use crate::maps::MapId;
use crate::profile::UserProfile;
use crate::renderer::{render_game, render_map_preview};
use crate::rng::Rng;
use crate::sound::SoundEngine;
use crate::sprites::SpriteAtlas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Home,
    Play,
    Create,
    Lobby,
    About,
}

struct InstantPreset {
    title: &'static str,
    map_id: MapId,
    max_players: usize,
    bots: usize,
    difficulty: Difficulty,
    local_p2: bool,
    sudden_death: bool,
}

const INSTANT_PRESETS: [InstantPreset; 5] = [
    InstantPreset {
        title: "Classic 4-Player Arena",
        map_id: MapId::Standard,
        max_players: 4,
        bots: 3,
        difficulty: Difficulty::Classic,
        local_p2: false,
        sudden_death: true,
    },
    InstantPreset {
        title: "5-Player Hearts Chaos",
        map_id: MapId::Hearts,
        max_players: 5,
        bots: 4,
        difficulty: Difficulty::Smart,
        local_p2: false,
        sudden_death: true,
    },
    InstantPreset {
        title: "One Passage Showdown",
        map_id: MapId::OnePassage,
        max_players: 4,
        bots: 3,
        difficulty: Difficulty::Smart,
        local_p2: false,
        sudden_death: true,
    },
    InstantPreset {
        title: "Walls · Ruthless Bots",
        map_id: MapId::Walls,
        max_players: 4,
        bots: 3,
        difficulty: Difficulty::Ruthless,
        local_p2: false,
        sudden_death: true,
    },
    InstantPreset {
        title: "Local 2-Player + 2 Bots",
        map_id: MapId::Standard,
        max_players: 4,
        bots: 2,
        difficulty: Difficulty::Classic,
        local_p2: true,
        sudden_death: true,
    },
];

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
    sudden_death: bool,
    auto_return_lobby: bool,
    seats: Vec<SeatConfig>,
    chat: Vec<ChatMessage>,
    next_seat_id: u32,
}

struct CreateForm {
    room_name: String,
    max_players: usize,
    map_id: MapId,
    difficulty: Difficulty,
    sudden_death: bool,
}

struct CustomizerDraft {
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
    account_menu_open: bool,
    customizer_draft: Option<CustomizerDraft>,
    chat_collapsed: bool,
    match_chat_hidden: bool,

    create_form: CreateForm,
    room: Option<RoomState>,

    demo_game: Option<Game>,
    demo_paused: bool,
    demo_canvas: Option<HtmlCanvasElement>,

    active_match: Option<Game>,
    match_canvas: Option<HtmlCanvasElement>,
    roster_dom: Vec<RosterItemDom>,

    last_frame_ms: f64,
    accumulator: f64,
}

impl App {
    pub fn mount() {
        let window = web_sys::window().expect("window");
        let doc = window.document().expect("document");
        let root = doc.get_element_by_id("app").expect("#app element");

        let mut atlas = SpriteAtlas::build(&doc);
        // Pre-warm the 5 default classic suit colors
        for i in 0..5 {
            atlas.ensure_robot_set(&doc, &default_seat_suit(i));
        }

        let profile = UserProfile::load();
        atlas.ensure_robot_set(&doc, &profile.suit_color());

        let sound = SoundEngine::new(profile.sound_enabled);
        let now = window.performance().map(|p| p.now()).unwrap_or(0.0);

        let app = Rc::new(RefCell::new(Self {
            window: window.clone(),
            doc: doc.clone(),
            root: root.clone(),
            atlas,
            sound,
            input: InputState::default(),
            profile,
            view: View::Home,
            account_menu_open: false,
            customizer_draft: None,
            chat_collapsed: false,
            match_chat_hidden: false,
            create_form: CreateForm {
                room_name: String::new(),
                max_players: 5,
                map_id: MapId::Standard,
                difficulty: Difficulty::Classic,
                sudden_death: true,
            },
            room: None,
            demo_game: None,
            demo_paused: false,
            demo_canvas: None,
            active_match: None,
            match_canvas: None,
            roster_dom: Vec::new(),
            last_frame_ms: now,
            accumulator: 0.0,
        }));

        app.borrow_mut().render_all();
        Self::attach_listeners(&app, &window, &doc, &root);
        Self::start_raf_loop(&app);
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
                    if is_typing_target(&ev) {
                        return;
                    }
                    let code = ev.code();
                    if st.active_match.is_some()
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
                    }
                    st.input.on_key_down(&code);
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
        let mut chat_dirty = false;

        for ev in pending_events {
            match ev {
                GameEvent::PlayBombPlant => self.sound.play_bomb_plant(),
                GameEvent::PlayExplosion(r) => self.sound.play_explosion(r),
                GameEvent::PlayPowerUp(k) => self.sound.play_powerup(k),
                GameEvent::PlayDamage => self.sound.play_damage(),
                GameEvent::PlayElimination => self.sound.play_elimination(),
                GameEvent::PlayCountdown(is_go) => self.sound.play_countdown(is_go),
                GameEvent::PlayVictory => self.sound.play_victory(),
                GameEvent::RosterChanged => roster_dirty = true,
                GameEvent::SystemLog(msg) => {
                    self.push_chat(true, None, msg);
                    chat_dirty = true;
                }
                GameEvent::MatchEnded {
                    p1_won,
                    p1_eliminations,
                    ..
                } => {
                    self.profile.record_match(p1_won, p1_eliminations);
                    if let Some(el) = self.doc.get_element_by_id("match-end-actions") {
                        let _ = el.set_attribute("style", "display: flex;");
                    }
                }
                GameEvent::ReturnToLobby => should_return_lobby = true,
            }
        }

        if roster_dirty {
            self.update_match_roster_dom();
        }
        if chat_dirty {
            self.sync_chat_dom();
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
    // Event Delegation
    // -------------------------------------------------------------------------
    fn handle_click(&mut self, ev: &MouseEvent) {
        let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };

        if self.account_menu_open && target.closest(".header-right").ok().flatten().is_none() {
            self.account_menu_open = false;
            self.render_account_dropdown();
        }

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
                self.account_menu_open = false;
                self.view = match val.as_str() {
                    "home" => View::Home,
                    "play" => {
                        if self.room.is_some() && self.view != View::Play {
                            View::Lobby
                        } else {
                            View::Play
                        }
                    }
                    "play-list" => View::Play,
                    "create" => View::Create,
                    "about" => View::About,
                    _ => View::Home,
                };
                self.render_all();
                self.window.scroll_to_with_x_and_y(0.0, 0.0);
            }
            "toggle-sfx" => {
                let next = !self.sound.enabled;
                self.sound.enabled = next;
                self.profile.sound_enabled = next;
                self.profile.save();
                if next {
                    self.sound.play_ui_click();
                }
                if self.active_match.is_some() {
                    if let Some(btn) = self.doc.get_element_by_id("match-sfx-btn") {
                        btn.set_inner_html(&format!(
                            "{} <span>{}</span>",
                            speaker_icon_svg(next),
                            if next { "sound on" } else { "muted" }
                        ));
                    }
                } else {
                    self.render_all();
                }
            }
            "toggle-account-menu" => {
                ev.stop_propagation();
                self.account_menu_open = !self.account_menu_open;
                self.render_account_dropdown();
            }
            "open-customizer" => {
                self.account_menu_open = false;
                self.render_account_dropdown();
                self.customizer_draft = Some(CustomizerDraft {
                    name: self.profile.name.clone(),
                    suit_hex: self.profile.suit_hex.clone(),
                    face: self.profile.face,
                });
                self.render_customizer_modal();
            }
            "close-customizer" => {
                self.customizer_draft = None;
                self.render_customizer_modal();
            }
            "backdrop-close-customizer" => {
                if target.id() == "customizer-backdrop" {
                    self.customizer_draft = None;
                    self.render_customizer_modal();
                }
            }
            "cust-suit" => {
                if let Some(ref mut d) = self.customizer_draft {
                    d.suit_hex = val;
                }
                self.sound.play_ui_click();
                self.render_customizer_modal();
            }
            "cust-part" => {
                // val format: "top:+1" / "mid:-1" / "bot:+1"
                if let Some((part, delta_s)) = val.split_once(':') {
                    let delta: i32 = delta_s.parse().unwrap_or(0);
                    if let Some(ref mut d) = self.customizer_draft {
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
                    self.render_customizer_modal();
                }
            }
            "cust-match-face" => {
                if let Some(ref mut d) = self.customizer_draft {
                    d.face = FaceConfig::matched(d.face.top);
                }
                self.sound.play_ui_click();
                self.render_customizer_modal();
            }
            "cust-random-face" => {
                let mut rng = Rng::from_entropy();
                if let Some(ref mut d) = self.customizer_draft {
                    d.face = FaceConfig {
                        top: rng.gen_range(FACE_COUNT as usize) as u8,
                        mid: rng.gen_range(FACE_COUNT as usize) as u8,
                        bot: rng.gen_range(FACE_COUNT as usize) as u8,
                    };
                }
                self.sound.play_ui_click();
                self.render_customizer_modal();
            }
            "cust-random-all" => {
                let mut rng = Rng::from_entropy();
                if let Some(ref mut d) = self.customizer_draft {
                    d.face = FaceConfig {
                        top: rng.gen_range(FACE_COUNT as usize) as u8,
                        mid: rng.gen_range(FACE_COUNT as usize) as u8,
                        bot: rng.gen_range(FACE_COUNT as usize) as u8,
                    };
                    d.suit_hex = SUIT_PRESETS[rng.gen_range(SUIT_PRESETS.len())].1.to_string();
                }
                self.sound.play_ui_click();
                self.render_customizer_modal();
            }
            "cust-save" => {
                if let Some(draft) = self.customizer_draft.take() {
                    let clean = draft.name.trim();
                    if !clean.is_empty() {
                        self.profile.name = clean.to_string();
                    }
                    self.profile.suit_hex = draft.suit_hex;
                    self.profile.face = draft.face.normalized();
                    self.profile.save();

                    let wanted_suit = self.profile.suit_color();
                    self.atlas.ensure_robot_set(&self.doc, &wanted_suit);

                    if let Some(ref mut room) = self.room {
                        if let Some(host) = room.seats.first_mut() {
                            let old_suit = host.suit.clone();
                            host.name = self.profile.name.clone();
                            host.face = self.profile.face;
                            host.suit = wanted_suit.clone();
                            for seat in room.seats.iter_mut().skip(1) {
                                if seat.suit.primary == wanted_suit.primary {
                                    seat.suit = old_suit.clone();
                                }
                            }
                        }
                    }
                }
                self.sound.play_ui_click();
                self.render_all();
            }
            "randomize-guest" => {
                let fresh = UserProfile::random();
                self.profile.name = fresh.name.clone();
                self.profile.face = fresh.face;
                self.profile.save();
                if let Some(ref mut room) = self.room {
                    if let Some(host) = room.seats.first_mut() {
                        host.name = fresh.name;
                        host.face = fresh.face;
                    }
                }
                self.account_menu_open = false;
                self.render_all();
            }
            "toggle-demo-pause" => {
                self.demo_paused = !self.demo_paused;
                if let Some(btn) = self.doc.get_element_by_id("demo-pause-btn") {
                    btn.set_text_content(Some(if self.demo_paused { "Resume" } else { "Pause" }));
                }
            }
            "preset-start" | "preset-lobby" => {
                if let Ok(idx) = val.parse::<usize>() {
                    if let Some(preset) = INSTANT_PRESETS.get(idx) {
                        self.sound.play_ui_click();
                        self.create_room(
                            preset.title,
                            preset.map_id,
                            preset.max_players,
                            preset.difficulty,
                            preset.sudden_death,
                            preset.local_p2,
                            preset.bots,
                        );
                        self.view = View::Lobby;
                        self.render_all();
                        if action == "preset-start" {
                            self.start_match();
                        }
                    }
                }
            }
            "set-max-players" => {
                if let Ok(n) = val.parse::<usize>() {
                    self.sound.play_ui_click();
                    self.create_form.max_players = n.clamp(2, 5);
                    self.render_all();
                }
            }
            "set-map" => {
                self.sound.play_ui_click();
                self.create_form.map_id = MapId::from_slug(&val);
                self.render_all();
            }
            "confirm-create-room" => {
                self.sound.play_ui_click();
                let name = if self.create_form.room_name.trim().is_empty() {
                    format!("{}'s room", self.profile.name)
                } else {
                    self.create_form.room_name.trim().to_string()
                };
                self.create_room(
                    &name,
                    self.create_form.map_id,
                    self.create_form.max_players,
                    self.create_form.difficulty,
                    self.create_form.sudden_death,
                    false,
                    0,
                );
                self.view = View::Lobby;
                self.render_all();
            }
            "lobby-leave" => {
                self.sound.play_ui_click();
                self.room = None;
                self.view = View::Play;
                self.render_all();
            }
            "lobby-add-bot" => {
                self.add_bot_to_room();
                self.sound.play_ui_click();
                self.render_all();
            }
            "lobby-fill-bots" => {
                while self
                    .room
                    .as_ref()
                    .map(|r| r.seats.len() < r.max_players)
                    .unwrap_or(false)
                {
                    self.add_bot_to_room();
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
            "lobby-toggle-chat" => {
                self.chat_collapsed = !self.chat_collapsed;
                self.render_all();
            }
            "start-match" | "rematch" => {
                self.start_match();
            }
            "match-toggle-chat" => {
                self.match_chat_hidden = !self.match_chat_hidden;
                if let Some(panel) = self.doc.get_element_by_id("match-chat-panel") {
                    let _ = panel.class_list().toggle_with_force("hidden", self.match_chat_hidden);
                }
                if let Some(ov) = self.doc.get_element_by_id("match-overlay") {
                    let _ = ov.class_list().toggle_with_force("chat-hidden", self.match_chat_hidden);
                }
                if let Some(btn) = self.doc.get_element_by_id("match-chat-toggle-btn") {
                    btn.set_text_content(Some(if self.match_chat_hidden {
                        "💬 show chat"
                    } else {
                        "💬 hide chat"
                    }));
                }
            }
            "match-leave" => {
                self.exit_match_to_lobby();
            }
            _ => {}
        }
    }

    fn handle_input(&mut self, ev: &Event) {
        let Some(inp) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        match inp.id().as_str() {
            "room-name-input" => self.create_form.room_name = inp.value(),
            "cust-name-input" => {
                if let Some(ref mut d) = self.customizer_draft {
                    d.name = inp.value();
                }
            }
            "cust-color-picker" => {
                let hex = inp.value();
                if let Some(ref mut d) = self.customizer_draft {
                    d.suit_hex = hex;
                }
                self.paint_customizer_previews();
            }
            _ => {}
        }
    }

    fn handle_change(&mut self, ev: &Event) {
        let Some(target) = ev.target() else { return };
        if let Ok(inp) = target.clone().dyn_into::<HtmlInputElement>() {
            if inp.name() == "bot-diff" {
                self.create_form.difficulty = Difficulty::from_str(&inp.value());
            } else if inp.id() == "sudden-death-chk" {
                self.create_form.sudden_death = inp.checked();
            } else if inp.id() == "cust-color-picker" {
                if let Some(ref mut d) = self.customizer_draft {
                    d.suit_hex = inp.value();
                }
                self.render_customizer_modal();
            }
        } else if let Ok(sel) = target.dyn_into::<HtmlSelectElement>() {
            if sel.id() == "lobby-map-select" {
                let m = MapId::from_slug(&sel.value());
                if let Some(ref mut r) = self.room {
                    r.map_id = m;
                }
                self.push_chat(true, None, format!("Map changed to {}.", m.name()));
                self.render_all();
            } else if sel.id() == "lobby-diff-select" {
                let d = Difficulty::from_str(&sel.value());
                if let Some(ref mut r) = self.room {
                    r.difficulty = d;
                    for s in &mut r.seats {
                        if s.is_bot {
                            s.difficulty = d;
                        }
                    }
                }
                self.push_chat(true, None, format!("Bot difficulty set to {}.", d.as_str()));
                self.render_all();
            }
        }
    }

    fn handle_submit(&mut self, ev: &Event) {
        let Some(form) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let fid = form.id();
        if fid == "lobby-chat-form" || fid == "match-chat-form" {
            ev.prevent_default();
            let input_id = if fid == "lobby-chat-form" {
                "lobby-chat-input"
            } else {
                "match-chat-input"
            };
            if let Some(inp) = self
                .doc
                .get_element_by_id(input_id)
                .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
            {
                let msg = inp.value().trim().to_string();
                if !msg.is_empty() {
                    inp.set_value("");
                    let author = self.profile.name.clone();
                    self.push_chat(false, Some(author), msg);
                    self.sync_chat_dom();
                    if fid == "match-chat-form" {
                        let _ = inp.blur();
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Room Management
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    fn create_room(
        &mut self,
        name: &str,
        map_id: MapId,
        max_players: usize,
        difficulty: Difficulty,
        sudden_death: bool,
        local_p2: bool,
        bots: usize,
    ) {
        let host_suit = self.profile.suit_color();
        self.atlas.ensure_robot_set(&self.doc, &host_suit);

        let host = SeatConfig {
            id: 1,
            name: self.profile.name.clone(),
            is_bot: false,
            is_host: true,
            local_player_index: Some(0),
            difficulty,
            suit: host_suit,
            face: self.profile.face,
        };
        self.room = Some(RoomState {
            name: name.to_string(),
            map_id,
            max_players: max_players.clamp(2, 5),
            difficulty,
            sudden_death,
            auto_return_lobby: true,
            seats: vec![host],
            chat: vec![ChatMessage {
                is_system: true,
                author: None,
                text: format!("{} joined the room.", self.profile.name),
                time: now_time_string(),
            }],
            next_seat_id: 2,
        });
        if local_p2 {
            self.add_local_p2();
        }
        for _ in 0..bots {
            self.add_bot_to_room();
        }
    }

    fn next_free_suit(seats: &[SeatConfig]) -> SuitColor {
        let used: HashSet<[u8; 3]> = seats.iter().map(|s| s.suit.primary).collect();
        for i in 0..SUIT_PRESETS.len() {
            let candidate = default_seat_suit(i);
            if !used.contains(&candidate.primary) {
                return candidate;
            }
        }
        default_seat_suit(seats.len())
    }

    fn add_bot_to_room(&mut self) {
        let Some(ref mut room) = self.room else { return };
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
            text: format!("{bot_name} was added to the room."),
            time: now_time_string(),
        });
        self.atlas.ensure_robot_set(&self.doc, &suit);
    }

    fn add_local_p2(&mut self) {
        let Some(ref mut room) = self.room else { return };
        if room.seats.len() >= room.max_players {
            return;
        }
        if room.seats.iter().any(|s| s.local_player_index == Some(1)) {
            return;
        }
        let suit = Self::next_free_suit(&room.seats);
        let seat_id = room.next_seat_id;
        room.next_seat_id += 1;
        room.seats.push(SeatConfig {
            id: seat_id,
            name: "Player 2".into(),
            is_bot: false,
            is_host: false,
            local_player_index: Some(1),
            difficulty: room.difficulty,
            suit: suit.clone(),
            face: bot_face_preset(1),
        });
        room.chat.push(ChatMessage {
            is_system: true,
            author: None,
            text: "Player 2 (WASD + Shift/E) joined the room.".into(),
            time: now_time_string(),
        });
        self.atlas.ensure_robot_set(&self.doc, &suit);
    }

    fn remove_seat(&mut self, seat_id: u32) {
        let Some(ref mut room) = self.room else { return };
        if let Some(pos) = room.seats.iter().position(|s| s.id == seat_id && !s.is_host) {
            let removed = room.seats.remove(pos);
            room.chat.push(ChatMessage {
                is_system: true,
                author: None,
                text: format!("{} left the room.", removed.name),
                time: now_time_string(),
            });
        }
    }

    fn push_chat(&mut self, is_system: bool, author: Option<String>, text: String) {
        let Some(ref mut room) = self.room else { return };
        room.chat.push(ChatMessage {
            is_system,
            author,
            text,
            time: now_time_string(),
        });
        if room.chat.len() > 80 {
            room.chat.remove(0);
        }
    }

    // -------------------------------------------------------------------------
    // Fullscreen Match Lifecycle
    // -------------------------------------------------------------------------
    fn start_match(&mut self) {
        let Some(ref room) = self.room else { return };
        if room.seats.len() < 2 {
            return;
        }
        self.demo_game = None;
        self.demo_canvas = None;
        self.push_chat(true, None, "Entering the arena in 3 seconds.".into());

        if let Some(body) = self.doc.body() {
            let _ = body.class_list().add_1("in-match");
        }

        let room_seats = self.room.as_ref().unwrap().seats.clone();
        for s in &room_seats {
            self.atlas.ensure_robot_set(&self.doc, &s.suit);
        }

        let room = self.room.as_ref().unwrap();
        let has_p2 = room.seats.iter().any(|s| s.local_player_index == Some(1));
        self.input.local_two_player = has_p2;
        self.input.clear();

        let game = Game::new(
            room.map_id,
            &room.seats,
            false,
            room.sudden_death,
            room.auto_return_lobby,
            None,
        );

        let room_name = escape_html(&room.name);
        let map_name = escape_html(room.map_id.name());
        let sound_on = self.sound.enabled;

        if let Some(slot) = self.doc.get_element_by_id("match-slot") {
            slot.set_inner_html(&format!(
                r##"
                <div class="match-overlay {chat_cls}" id="match-overlay" role="dialog" aria-label="Teslatron Match">
                  <div class="match-window">
                    <div class="match-topbar">
                      <div class="match-topbar-left">
                        {logo}
                        <span>{room_name}</span>
                        <span class="lobby-subtitle">({map_name})</span>
                      </div>
                      <div class="match-topbar-right">
                        <button type="button" class="match-bar-btn" id="match-sfx-btn" data-action="toggle-sfx">
                          {spk} <span>{sfx_lbl}</span>
                        </button>
                        <button type="button" class="match-bar-btn" id="match-chat-toggle-btn" data-action="match-toggle-chat">
                          💬 {chat_btn}
                        </button>
                        <button type="button" class="match-bar-btn leave" data-action="match-leave">&rarr; leave</button>
                      </div>
                    </div>
                    <div class="match-body">
                      <aside class="match-roster" id="match-roster"></aside>
                      <div class="match-arena-wrap">
                        <canvas class="match-arena-canvas" id="match-arena-canvas" width="{gw}" height="{gh}" role="application" aria-label="Teslatron WebAssembly arena"></canvas>
                        <div class="match-end-actions" id="match-end-actions" style="display: none;">
                          <button type="button" class="btn-action" data-action="rematch">rematch &raquo;</button>
                          <button type="button" class="btn-secondary" data-action="match-leave" style="padding:10px 18px; font-size:13px;">back to lobby</button>
                        </div>
                      </div>
                      <aside class="match-chat-panel {chat_hidden}" id="match-chat-panel">
                        <div class="match-chat-messages" id="match-chat-messages"></div>
                        <form class="match-chat-form" id="match-chat-form">
                          <input type="text" class="text-input" id="match-chat-input" placeholder="type a message..." maxlength="160" autocomplete="off" />
                          <button type="submit" class="chat-send-btn" title="Send">➤</button>
                        </form>
                      </aside>
                    </div>
                  </div>
                </div>
                "##,
                chat_cls = if self.match_chat_hidden { "chat-hidden" } else { "" },
                logo = ROBOT_LOGO_SVG,
                room_name = room_name,
                map_name = map_name,
                spk = speaker_icon_svg(sound_on),
                sfx_lbl = if sound_on { "sound on" } else { "muted" },
                chat_btn = if self.match_chat_hidden { "show chat" } else { "hide chat" },
                gw = GAME_WIDTH,
                gh = GAME_HEIGHT,
                chat_hidden = if self.match_chat_hidden { "hidden" } else { "" },
            ));
        }

        self.match_canvas = self
            .doc
            .get_element_by_id("match-arena-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok());
        self.active_match = Some(game);
        self.build_match_roster_dom();
        self.update_match_roster_dom();
        self.sync_chat_dom();
    }

    fn exit_match_to_lobby(&mut self) {
        self.active_match = None;
        self.match_canvas = None;
        self.roster_dom.clear();
        self.input.clear();
        if let Some(body) = self.doc.body() {
            let _ = body.class_list().remove_1("in-match");
        }
        if let Some(slot) = self.doc.get_element_by_id("match-slot") {
            slot.set_inner_html("");
        }
        self.view = View::Lobby;
        self.render_all();
    }

    fn build_match_roster_dom(&mut self) {
        self.roster_dom.clear();
        let (Some(ref game), Some(container)) =
            (&self.active_match, self.doc.get_element_by_id("match-roster"))
        else {
            return;
        };
        container.set_inner_html("");

        for p in &game.players {
            let card = self.doc.create_element("div").unwrap();
            card.set_class_name("roster-card");
            let _ = card.set_attribute(
                "style",
                &format!("background:{}; border-color:{};", p.suit.card_bg, p.suit.card_border),
            );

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
                r#"<div class="roster-name-bar">{name}</div>
                   <div class="roster-card-inner">
                     <canvas class="roster-avatar-canvas" width="58" height="78"></canvas>
                     <div class="roster-meters">{b}{l}{h}</div>
                   </div>"#,
                name = escape_html(&p.name),
                b = make_meter("bomb"),
                l = make_meter("lightning"),
                h = make_meter("heart"),
            ));

            let av_canvas: HtmlCanvasElement = card
                .query_selector(".roster-avatar-canvas")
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

    fn sync_chat_dom(&self) {
        let Some(ref room) = self.room else { return };
        let mut html = String::new();
        for m in &room.chat {
            if m.is_system {
                html.push_str(&format!(
                    r#"<div class="chat-msg-row"><span class="chat-msg-text chat-msg-system">{}</span><span class="chat-msg-time">{}</span></div>"#,
                    escape_html(&m.text),
                    escape_html(&m.time)
                ));
            } else {
                let auth = m.author.as_deref().unwrap_or("Player");
                html.push_str(&format!(
                    r#"<div class="chat-msg-row"><span class="chat-msg-text"><span class="chat-msg-author">{}:</span> {}</span><span class="chat-msg-time">{}</span></div>"#,
                    escape_html(auth),
                    escape_html(&m.text),
                    escape_html(&m.time)
                ));
            }
        }
        for id in ["lobby-chat-messages", "match-chat-messages"] {
            if let Some(el) = self.doc.get_element_by_id(id) {
                el.set_inner_html(&html);
                el.set_scroll_top(el.scroll_height());
            }
        }
    }

    // -------------------------------------------------------------------------
    // Full SPA Page Rendering
    // -------------------------------------------------------------------------
    fn update_title(&self) {
        let title = match self.view {
            View::Home => "Teslatron | home".to_string(),
            View::Play => "Teslatron | play".to_string(),
            View::Create => "Teslatron | create room".to_string(),
            View::Lobby => match &self.room {
                Some(r) => format!("Teslatron | {}", r.name),
                None => "Teslatron | lobby".to_string(),
            },
            View::About => "Teslatron | about".to_string(),
        };
        self.doc.set_title(&title);
    }

    fn render_all(&mut self) {
        self.demo_game = None;
        self.demo_canvas = None;
        self.update_title();

        let sound_on = self.sound.enabled;
        let play_active = matches!(self.view, View::Play | View::Create | View::Lobby);

        self.root.set_inner_html(&format!(
            r##"
            <div class="site-shell">
              <header class="site-header">
                <a href="#home" class="brand-link" data-action="nav" data-val="home" aria-label="Teslatron Home">
                  <img src="./assets/images/classic-logo.svg" alt="TESLATRON" class="brand-wordmark" style="height:36px;" />
                </a>
                <nav class="site-nav" aria-label="Main navigation">
                  <button type="button" class="nav-btn {h_act}" data-action="nav" data-val="home">home</button>
                  <button type="button" class="nav-btn {p_act}" data-action="nav" data-val="play">play</button>
                  <button type="button" class="nav-btn {a_act}" data-action="nav" data-val="about">about</button>
                </nav>
                <div class="header-right">
                  <button type="button" class="sfx-toggle-btn" data-action="toggle-sfx" title="Toggle Retro Sound Effects">
                    {spk}
                    <span>{sfx_lbl}</span>
                  </button>
                  <button type="button" class="account-btn" data-action="toggle-account-menu">
                    <canvas class="account-avatar-mini" id="header-avatar-canvas" width="29" height="39"></canvas>
                    <span>{pname}</span>
                    <span class="account-caret">▼</span>
                  </button>
                  <div id="account-dropdown-slot"></div>
                </div>
              </header>
              <main class="site-main" id="site-main"></main>
              <footer class="site-footer">
                <span>teslatron · 100% Rust + WebAssembly v2.0</span>
                <span>/</span>
                <button type="button" data-action="nav" data-val="about">about Ninja Games</button>
                <span>/</span>
                <button type="button" data-action="open-customizer">customize profile</button>
              </footer>
            </div>
            <div id="modal-slot"></div>
            <div id="match-slot"></div>
            "##,
            h_act = if self.view == View::Home { "active" } else { "" },
            p_act = if play_active { "active" } else { "" },
            a_act = if self.view == View::About { "active" } else { "" },
            spk = speaker_icon_svg(sound_on),
            sfx_lbl = if sound_on { "SFX" } else { "Muted" },
            pname = escape_html(&self.profile.name),
        ));

        if let Some(av) = self
            .doc
            .get_element_by_id("header-avatar-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        {
            self.atlas.render_face(&self.doc, &self.profile.face, &av, false);
        }

        self.render_account_dropdown();

        if let Some(main) = self.doc.get_element_by_id("site-main") {
            match self.view {
                View::Home => self.render_home(&main),
                View::Play => self.render_play(&main),
                View::Create => self.render_create(&main),
                View::Lobby => self.render_lobby(&main),
                View::About => self.render_about(&main),
            }
        }

        if self.customizer_draft.is_some() {
            self.render_customizer_modal();
        }
    }

    fn render_account_dropdown(&self) {
        let Some(slot) = self.doc.get_element_by_id("account-dropdown-slot") else {
            return;
        };
        if !self.account_menu_open {
            slot.set_inner_html("");
            return;
        }
        let wins = self.profile.stats.wins;
        let rank = get_rank_title(wins);
        slot.set_inner_html(&format!(
            r##"
            <div class="account-dropdown">
              <div class="account-dropdown-header">
                <div class="account-rank-label">Rank · {wins} win{s}</div>
                <div class="account-rank-title">{rank}</div>
              </div>
              <button type="button" class="dropdown-item" data-action="open-customizer">Customize face &amp; suit</button>
              <button type="button" class="dropdown-item" data-action="preset-start" data-val="0">Quick 4-player match</button>
              <button type="button" class="dropdown-item" data-action="randomize-guest">Randomize guest identity</button>
            </div>
            "##,
            wins = wins,
            s = if wins == 1 { "" } else { "s" },
            rank = escape_html(rank),
        ));
    }

    fn render_home(&mut self, main: &Element) {
        let wins = self.profile.stats.wins;
        let kos = self.profile.stats.eliminations;
        let rank = get_rank_title(wins);

        main.set_inner_html(&format!(
            r##"
            <section class="card hero-card">
              <div class="hero-left">
                <img src="./assets/images/classic-logo.svg" alt="TESLATRON" class="hero-wordmark" />
                <p class="hero-copy">
                  Teslatron is a Bomberman-style multiplayer game where you plant bombs, dodge explosions,
                  and outsmart your opponents on your quest to become the Teslatron God!
                </p>
                <button type="button" class="btn-action" data-action="nav" data-val="play">play now &raquo;</button>
              </div>
              <div class="hero-right hero-right-fade">
                <img src="./assets/images/arena.svg" alt="Teslatron Arena" class="hero-img-fit" />
              </div>
            </section>

            <div class="home-lower-grid">
              <section class="card">
                <div class="card-header"><h2>how to play</h2></div>
                <div class="card-body how-to-play-grid">
                  <div class="demo-preview-wrap">
                    <canvas class="demo-preview-canvas" id="home-demo-canvas" width="429" height="363"></canvas>
                    <button type="button" class="demo-pause-btn" id="demo-pause-btn" data-action="toggle-demo-pause">Pause</button>
                  </div>
                  <div class="controls-block">
                    <div class="keys-row">
                      <div class="key-group">
                        <div class="arrow-pad">
                          <span class="keycap">↑</span>
                          <div class="arrow-row">
                            <span class="keycap">←</span>
                            <span class="keycap">↓</span>
                            <span class="keycap">→</span>
                          </div>
                        </div>
                        <span class="key-caption">move</span>
                      </div>
                      <div class="key-group">
                        <span class="keycap keycap-space">Space</span>
                        <span class="key-caption">plant bomb</span>
                      </div>
                    </div>
                    <div class="powerups-row">
                      <div class="powerup-item">
                        <canvas class="powerup-icon-canvas" data-pu="bomb" width="33" height="32"></canvas>
                        <span class="powerup-label">extra<br/>bomb</span>
                      </div>
                      <div class="powerup-item">
                        <canvas class="powerup-icon-canvas" data-pu="lightning" width="33" height="32"></canvas>
                        <span class="powerup-label">longer<br/>blasts</span>
                      </div>
                      <div class="powerup-item">
                        <canvas class="powerup-icon-canvas" data-pu="boot" width="33" height="32"></canvas>
                        <span class="powerup-label">speed<br/>boost</span>
                      </div>
                      <div class="powerup-item">
                        <canvas class="powerup-icon-canvas" data-pu="heart" width="33" height="32"></canvas>
                        <span class="powerup-label">extra<br/>life</span>
                      </div>
                    </div>
                  </div>
                </div>
              </section>

              <section class="card">
                <div class="card-header"><h2>Quick arenas</h2></div>
                <div class="card-body">
                  <div class="stats-strip">
                    <span>Rank: <strong>{rank}</strong></span>
                    <span>{wins}W · {kos} KOs</span>
                  </div>
                  <div class="quick-list">
                    <div class="quick-row">
                      <span class="quick-meta">Standard · 4 players · Classic bots</span>
                      <button type="button" class="quick-action" data-action="preset-start" data-val="0">Jump into Classic 4-Player &raquo;</button>
                    </div>
                    <div class="quick-row">
                      <span class="quick-meta">Hearts · 5 players · Smart bots</span>
                      <button type="button" class="quick-action" data-action="preset-start" data-val="1">5-Player Hearts Chaos &raquo;</button>
                    </div>
                    <div class="quick-row">
                      <span class="quick-meta">Standard · 2 humans (Arrows + WASD) + 2 bots</span>
                      <button type="button" class="quick-action" data-action="preset-start" data-val="4">Local 2-Player Couch Match &raquo;</button>
                    </div>
                    <div class="quick-row">
                      <span class="quick-meta">35,937 face combos &amp; custom RGB suit color</span>
                      <button type="button" class="quick-action" data-action="open-customizer">Customize your face &amp; suit &raquo;</button>
                    </div>
                  </div>
                </div>
              </section>
            </div>
            "##,
            rank = escape_html(rank),
            wins = wins,
            kos = kos,
        ));

        if let Ok(nodes) = main.query_selector_all(".powerup-icon-canvas") {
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

        self.demo_paused = false;
        self.demo_canvas = self
            .doc
            .get_element_by_id("home-demo-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok());
        self.demo_game = Some(Game::new_demo());
    }

    fn render_play(&self, main: &Element) {
        let mut rows = String::new();
        for (idx, p) in INSTANT_PRESETS.iter().enumerate() {
            rows.push_str(&format!(
                r##"<tr>
                  <td><span class="status-dot"></span><strong>{title}</strong></td>
                  <td>{map}</td>
                  <td>{n}/{n}</td>
                  <td>{diff}</td>
                  <td style="text-align:right;">
                    <button type="button" class="btn-secondary" data-action="preset-lobby" data-val="{idx}">lobby</button>
                    <button type="button" class="btn-secondary" style="color:var(--color-action); border-color:var(--color-action);" data-action="preset-start" data-val="{idx}">play &raquo;</button>
                  </td>
                </tr>"##,
                title = escape_html(p.title),
                map = escape_html(p.map_id.name()),
                n = p.max_players,
                diff = p.difficulty.label(),
                idx = idx,
            ));
        }

        main.set_inner_html(&format!(
            r##"
            <section class="card play-banner">
              <div class="play-banner-left">
                <h1>start a game</h1>
                <p>Pick one of the four classic maps, then add computer players or a local friend in the lobby.</p>
                <button type="button" class="btn-action" data-action="nav" data-val="create">create room &raquo;</button>
              </div>
              <div class="hero-right">{banner}</div>
            </section>
            <section class="card">
              <div class="card-header">
                <h2>instant arenas</h2>
                <span class="lobby-subtitle">{cnt} ready rooms · 4 classic maps · Rust WASM engine</span>
              </div>
              <div class="card-body" style="padding: 4px 8px;">
                <table class="preset-rooms-table">
                  <thead><tr><th>Room</th><th>Map</th><th>Seats</th><th>AI</th><th></th></tr></thead>
                  <tbody>{rows}</tbody>
                </table>
              </div>
            </section>
            "##,
            banner = PLAY_BANNER_SVG,
            cnt = INSTANT_PRESETS.len(),
            rows = rows,
        ));
    }

    fn render_create(&self, main: &Element) {
        let mut counts = String::new();
        for n in 2..=5 {
            counts.push_str(&format!(
                r#"<button type="button" class="count-btn {sel}" data-action="set-max-players" data-val="{n}">{n}</button>"#,
                sel = if self.create_form.max_players == n { "selected" } else { "" },
                n = n,
            ));
        }

        let mut map_tiles = String::new();
        for m in MapId::ALL {
            map_tiles.push_str(&format!(
                r#"<button type="button" class="map-tile-btn {sel}" data-action="set-map" data-val="{slug}">
                  <canvas class="map-preview-canvas" data-preview-map="{slug}" width="195" height="165"></canvas>
                  <span class="map-tile-name">{name}</span>
                </button>"#,
                sel = if self.create_form.map_id == m { "selected" } else { "" },
                slug = m.slug(),
                name = escape_html(m.name()),
            ));
        }

        main.set_inner_html(&format!(
            r##"
            <section class="card create-room-panel">
              <div class="create-room-top">
                <h1>create room</h1>
                <button type="button" class="text-link-btn" data-action="nav" data-val="play-list">&larr; back to arenas</button>
              </div>
              <div class="create-room-grid">
                <div>
                  <div class="form-field">
                    <label class="form-label" for="room-name-input">room name (optional)</label>
                    <input type="text" id="room-name-input" class="text-input" maxlength="32"
                      placeholder="{pname}'s room" value="{rname}" />
                  </div>
                  <div class="form-field">
                    <span class="form-label">max players</span>
                    <div class="player-count-row">{counts}</div>
                  </div>
                  <div class="form-field">
                    <span class="form-label">bot difficulty</span>
                    <div class="radio-stack">
                      <label class="radio-option">
                        <input type="radio" name="bot-diff" value="classic" {c_chk} />
                        <div><span class="radio-title">classic</span><span class="radio-desc">Balanced Ninja Games arcade pace for casual matches.</span></div>
                      </label>
                      <label class="radio-option">
                        <input type="radio" name="bot-diff" value="smart" {s_chk} />
                        <div><span class="radio-title">smart</span><span class="radio-desc">Hunts power-ups, dodges chains, and plays tactically.</span></div>
                      </label>
                      <label class="radio-option">
                        <input type="radio" name="bot-diff" value="ruthless" {r_chk} />
                        <div><span class="radio-title">ruthless</span><span class="radio-desc">Fast reflexes and aggressive corner trapping.</span></div>
                      </label>
                    </div>
                  </div>
                  <div class="form-field">
                    <label class="radio-option">
                      <input type="checkbox" id="sudden-death-chk" {sd_chk} />
                      <div><span class="radio-title">sudden death (final 30s)</span><span class="radio-desc">Indestructible walls spiral inward when 0:30 remains.</span></div>
                    </label>
                  </div>
                  <button type="button" class="btn-action btn-action-full" data-action="confirm-create-room">create room</button>
                </div>
                <div>
                  <span class="form-label">choose a map</span>
                  <div class="map-picker-grid">{map_tiles}</div>
                  <p class="map-desc-caption">{desc}</p>
                </div>
              </div>
            </section>
            "##,
            pname = escape_html(&self.profile.name),
            rname = escape_html(&self.create_form.room_name),
            counts = counts,
            c_chk = if self.create_form.difficulty == Difficulty::Classic { "checked" } else { "" },
            s_chk = if self.create_form.difficulty == Difficulty::Smart { "checked" } else { "" },
            r_chk = if self.create_form.difficulty == Difficulty::Ruthless { "checked" } else { "" },
            sd_chk = if self.create_form.sudden_death { "checked" } else { "" },
            map_tiles = map_tiles,
            desc = escape_html(self.create_form.map_id.description()),
        ));

        if let Ok(nodes) = main.query_selector_all("[data-preview-map]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    let slug = c.get_attribute("data-preview-map").unwrap_or_default();
                    render_map_preview(&c, MapId::from_slug(&slug), &self.atlas);
                }
            }
        }
    }

    fn render_lobby(&mut self, main: &Element) {
        if self.room.is_none() {
            let name = format!("{}'s room", self.profile.name);
            self.create_room(
                &name,
                self.create_form.map_id,
                self.create_form.max_players,
                self.create_form.difficulty,
                self.create_form.sudden_death,
                false,
                0,
            );
        }
        let room = self.room.as_ref().unwrap();
        let has_open = room.seats.len() < room.max_players;
        let has_p2 = room.seats.iter().any(|s| s.local_player_index == Some(1));
        let can_start = room.seats.len() >= 2;

        let mut seats_html = String::new();
        for i in 0..room.max_players {
            if let Some(seat) = room.seats.get(i) {
                let role = if seat.is_host {
                    r#"<span class="seat-role">you · host</span>"#.to_string()
                } else {
                    format!(
                        r#"<button type="button" class="text-link-btn" style="font-size:11.5px;" data-action="lobby-remove-seat" data-val="{}">remove</button>"#,
                        seat.id
                    )
                };
                let p2_tag = if seat.local_player_index == Some(1) {
                    r#" <span class="seat-role">(WASD)</span>"#
                } else {
                    ""
                };
                seats_html.push_str(&format!(
                    r#"<div class="seat-card">
                      <div class="seat-avatar-frame">
                        <canvas class="seat-avatar-canvas" data-seat-idx="{i}" width="58" height="78"></canvas>
                        <span class="seat-color-dot" style="background:{col};" title="{lbl} suit"></span>
                      </div>
                      <div class="seat-name">{num} {name}{p2_tag}</div>
                      {role}
                    </div>"#,
                    i = i,
                    col = seat.suit.hex,
                    lbl = escape_html(&seat.suit.label),
                    num = i + 1,
                    name = escape_html(&seat.name),
                    p2_tag = p2_tag,
                    role = role,
                ));
            } else {
                seats_html.push_str(&format!(
                    r#"<div class="seat-card">
                      <div class="seat-avatar-frame">
                        <canvas class="seat-avatar-canvas" data-open-seat="true" width="58" height="78"></canvas>
                      </div>
                      <div class="seat-name" style="font-weight:400; color:#49473f;">{} open seat</div>
                    </div>"#,
                    i + 1
                ));
            }
        }

        let helper_html = if has_open {
            format!(
                r#"<div class="lobby-helper-row">
                  {hint}
                  <div class="lobby-action-links">
                    <button type="button" class="text-link-btn" data-action="lobby-add-bot">add bot</button>
                    <button type="button" class="text-link-btn" data-action="lobby-fill-bots">fill seats with bots</button>
                    {p2_btn}
                  </div>
                </div>"#,
                hint = if !can_start {
                    r#"<span style="font-size:12.5px;">Add a bot or a local friend to start.</span>"#
                } else {
                    ""
                },
                p2_btn = if !has_p2 {
                    r#"<button type="button" class="text-link-btn" data-action="lobby-add-p2">add local player 2 (WASD)</button>"#
                } else {
                    ""
                },
            )
        } else {
            r#"<div style="border-top:1px solid #ded7c6; margin-bottom:16px;"></div>"#.to_string()
        };

        let mut map_opts = String::new();
        for m in MapId::ALL {
            map_opts.push_str(&format!(
                r#"<option value="{}" {}>{}</option>"#,
                m.slug(),
                if m == room.map_id { "selected" } else { "" },
                escape_html(m.name())
            ));
        }

        let chat_body = if self.chat_collapsed {
            String::new()
        } else {
            r#"<div class="chat-messages" id="lobby-chat-messages"></div>
               <form class="chat-form" id="lobby-chat-form">
                 <input type="text" class="text-input" id="lobby-chat-input" placeholder="type a message..." maxlength="160" autocomplete="off" />
                 <button type="submit" class="chat-send-btn" title="Send">➤</button>
               </form>"#
                .to_string()
        };

        main.set_inner_html(&format!(
            r##"
            <section class="card">
              <div class="card-header">
                <div class="lobby-header-left">
                  <h2>{rname}</h2>
                  <span class="lobby-subtitle">{mname} · {diff} AI</span>
                </div>
                <button type="button" class="text-link-btn" data-action="lobby-leave">&rarr; leave</button>
              </div>
              <div class="card-body">
                <div class="lobby-seats-row">{seats}</div>
                {helper}
                <div class="lobby-start-row">
                  <button type="button" class="btn-action" data-action="start-match" {dis}>start match &raquo;</button>
                  <div class="lobby-inline-controls">
                    <label>Map: <select class="inline-select" id="lobby-map-select">{map_opts}</select></label>
                    <label>AI:
                      <select class="inline-select" id="lobby-diff-select">
                        <option value="classic" {dc}>Classic</option>
                        <option value="smart" {ds}>Smart</option>
                        <option value="ruthless" {dr}>Ruthless</option>
                      </select>
                    </label>
                  </div>
                </div>
              </div>
              <div class="chat-section">
                <div class="chat-header-bar" data-action="lobby-toggle-chat">
                  <span>chat</span>
                  <span>{ch_sign}</span>
                </div>
                {chat_body}
              </div>
            </section>
            "##,
            rname = escape_html(&room.name),
            mname = escape_html(room.map_id.name()),
            diff = room.difficulty.as_str(),
            seats = seats_html,
            helper = helper_html,
            dis = if can_start { "" } else { "disabled" },
            map_opts = map_opts,
            dc = if room.difficulty == Difficulty::Classic { "selected" } else { "" },
            ds = if room.difficulty == Difficulty::Smart { "selected" } else { "" },
            dr = if room.difficulty == Difficulty::Ruthless { "selected" } else { "" },
            ch_sign = if self.chat_collapsed { "+" } else { "−" },
            chat_body = chat_body,
        ));

        if let Ok(nodes) = main.query_selector_all("[data-seat-idx]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    if let Ok(idx) = c.get_attribute("data-seat-idx").unwrap_or_default().parse::<usize>() {
                        if let Some(seat) = room.seats.get(idx) {
                            self.atlas.render_face(&self.doc, &seat.face, &c, false);
                        }
                    }
                }
            }
        }
        if let Ok(nodes) = main.query_selector_all("[data-open-seat]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    draw_canvas_fit(&c, &self.atlas.open_seat_avatar);
                }
            }
        }
        self.sync_chat_dom();
    }

    fn render_about(&self, main: &Element) {
        main.set_inner_html(
            r##"
            <section class="card">
              <div class="about-content">
                <p>
                  Teslatron is a game with a rich history. Originally developed by Ninja Games, a small game studio
                  founded in Gothenburg, Sweden, in 1999, the game was created by Maciek Drejak, with design and
                  graphics by Jesper “Duffe” Skoog.
                </p>
                <p>
                  The first public beta was released in December 2000, during the golden age of Java-based browser games.
                  Throughout the early 2000s, Teslatron grew in popularity on Swedish gaming portals such as Aftonbladet,
                  Spelarkaden, and Blip.se, attracting players worldwide competing for the title of <strong>Teslatron God</strong>.
                </p>
                <p>
                  Like many browser games from that era, Teslatron faded away as browsers stopped supporting Java applets.
                </p>
                <h2>100% Rust + WebAssembly Restoration</h2>
                <p>
                  This open preservation build is engineered completely in <strong>Rust</strong> compiled to
                  <strong>WebAssembly</strong> (<code>wasm32-unknown-unknown</code> + <code>wasm-bindgen</code> +
                  <code>web-sys</code>) with the classic sprites, 3-part mix-and-match face customizer (35,937
                  combinations), custom RGB robot suit recoloring, all four classic Ninja Games maps
                  (<strong>Standard</strong>, <strong>One Passage</strong>, <strong>Walls</strong>, and
                  <strong>Hearts</strong>), tactical BFS bots, local 2-player support, and synthesized retro Web Audio SFX.
                </p>
                <div style="margin-top:4px;">
                  <button type="button" class="btn-action" data-action="nav" data-val="play">play now &raquo;</button>
                </div>
                <div class="about-gallery">
                  <img src="./assets/images/ninja-games.gif" alt="Ninja Games original logo" />
                  <img src="./assets/images/teslatron-original.png" alt="Original Teslatron title card" />
                </div>
              </div>
            </section>
            "##,
        );
    }

    // -------------------------------------------------------------------------
    // 3-Part Ninja Games Face Mixer + Custom RGB Suit Color Modal
    // -------------------------------------------------------------------------
    fn render_customizer_modal(&mut self) {
        let Some(slot) = self.doc.get_element_by_id("modal-slot") else {
            return;
        };
        let Some(ref draft) = self.customizer_draft else {
            slot.set_inner_html("");
            return;
        };

        let suit_swatches: String = SUIT_PRESETS
            .iter()
            .map(|(lbl, hex)| {
                format!(
                    r#"<button type="button" class="swatch-btn {sel}" style="background:{hex};" title="{lbl}" data-action="cust-suit" data-val="{hex}"></button>"#,
                    sel = if draft.suit_hex.eq_ignore_ascii_case(hex) { "selected" } else { "" },
                )
            })
            .collect();

        slot.set_inner_html(&format!(
            r##"
            <div class="modal-backdrop" id="customizer-backdrop" data-action="backdrop-close-customizer">
              <div class="modal-card" role="dialog" aria-label="Customize Profile">
                <div class="card-header">
                  <h2>customize face &amp; robot suit</h2>
                  <button type="button" class="text-link-btn" data-action="close-customizer">✕ close</button>
                </div>
                <div class="card-body">
                  <div class="customizer-grid">
                    <div class="customizer-preview-col">
                      <canvas class="customizer-avatar-big" id="cust-avatar-canvas" width="116" height="156"></canvas>
                      <div class="customizer-robot-strip">
                        <canvas id="cust-robot-down" width="62" height="92" style="width:46px; height:69px;"></canvas>
                        <canvas id="cust-robot-win" width="64" height="92" style="width:48px; height:69px;"></canvas>
                      </div>
                      <button type="button" class="btn-secondary" data-action="cust-random-all" style="width:100%;">randomize all</button>
                    </div>

                    <div>
                      <div class="form-field" style="margin-bottom:14px;">
                        <label class="form-label" for="cust-name-input">display name</label>
                        <input type="text" id="cust-name-input" class="text-input" maxlength="20" value="{name}" />
                      </div>

                      <div class="form-field" style="margin-bottom:16px;">
                        <span class="form-label">robot suit color (presets or custom)</span>
                        <div class="swatch-row" style="align-items:center;">
                          {suits}
                          <label class="custom-color-wrap" title="Pick any custom RGB suit color">
                            <input type="color" id="cust-color-picker" class="custom-color-input" value="{suit_hex}" />
                            <span>custom</span>
                          </label>
                        </div>
                      </div>

                      <div class="form-field" style="margin-bottom:14px;">
                        <span class="form-label">mix &amp; match face parts (33 × 33 × 33)</span>
                        <div class="face-stepper-row">
                          <span class="face-stepper-label">Hair / Hat</span>
                          <button type="button" class="face-stepper-btn" data-action="cust-part" data-val="top:-1">&lsaquo;</button>
                          <span class="face-stepper-val">{top_n} / {fc}</span>
                          <button type="button" class="face-stepper-btn" data-action="cust-part" data-val="top:+1">&rsaquo;</button>
                        </div>
                        <div class="face-stepper-row">
                          <span class="face-stepper-label">Eyes / Shades</span>
                          <button type="button" class="face-stepper-btn" data-action="cust-part" data-val="mid:-1">&lsaquo;</button>
                          <span class="face-stepper-val">{mid_n} / {fc}</span>
                          <button type="button" class="face-stepper-btn" data-action="cust-part" data-val="mid:+1">&rsaquo;</button>
                        </div>
                        <div class="face-stepper-row">
                          <span class="face-stepper-label">Mouth / Shirt</span>
                          <button type="button" class="face-stepper-btn" data-action="cust-part" data-val="bot:-1">&lsaquo;</button>
                          <span class="face-stepper-val">{bot_n} / {fc}</span>
                          <button type="button" class="face-stepper-btn" data-action="cust-part" data-val="bot:+1">&rsaquo;</button>
                        </div>
                        <div style="display:flex; gap:8px; margin-top:10px;">
                          <button type="button" class="btn-secondary" data-action="cust-match-face">match full face</button>
                          <button type="button" class="btn-secondary" data-action="cust-random-face">shuffle face parts</button>
                        </div>
                      </div>

                      <div style="display:flex; gap:10px; justify-content:flex-end; padding-top:6px; border-top:1px solid #e6dfd0;">
                        <button type="button" class="btn-secondary" data-action="close-customizer">cancel</button>
                        <button type="button" class="btn-action" data-action="cust-save" style="padding:8px 20px;">save profile</button>
                      </div>
                    </div>
                  </div>
                </div>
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

        self.paint_customizer_previews();
    }

    fn paint_customizer_previews(&mut self) {
        let Some(ref draft) = self.customizer_draft else {
            return;
        };
        let face = draft.face;
        let suit = SuitColor::from_hex(&draft.suit_hex, "Custom");
        self.atlas.ensure_robot_set(&self.doc, &suit);

        if let Some(av) = self
            .doc
            .get_element_by_id("cust-avatar-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        {
            self.atlas.render_face(&self.doc, &face, &av, false);
        }
        if let Some(set) = self.atlas.get_robot_set(suit.primary) {
            if let Some(rb) = self
                .doc
                .get_element_by_id("cust-robot-down")
                .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
            {
                draw_canvas_fit(&rb, set.walk_frame(Direction::Down, 2));
            }
            if let Some(rw) = self
                .doc
                .get_element_by_id("cust-robot-win")
                .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
            {
                draw_canvas_fit(&rw, &set.victory[1]);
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
