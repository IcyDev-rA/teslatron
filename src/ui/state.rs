use std::collections::HashSet;

use web_sys::{Document, Element, HtmlCanvasElement};

use crate::config::{
    bot_face_preset, default_seat_suit, Difficulty, FaceConfig, SuitColor, FACE_COUNT, SUIT_PRESETS,
};
use crate::entities::SeatConfig;
use crate::maps::MapId;
use crate::profile::UserProfile;
use crate::rng::Rng;
use crate::sprites::SpriteAtlas;

use super::dom::now_time_string;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Title,
    Lobby,
    Lab,
    Manual,
    About,
    InGame,
}

pub struct ChatMessage {
    pub is_system: bool,
    pub author: Option<String>,
    pub text: String,
    pub time: String,
}

pub struct RosterItemDom {
    pub player_id: u32,
    pub card: Element,
    pub avatar_canvas: HtmlCanvasElement,
    pub was_alive: bool,
}

/// Encapsulated Match Lobby state & seat management operations.
pub struct RoomState {
    pub name: String,
    pub map_id: MapId,
    pub max_players: usize,
    pub difficulty: Difficulty,
    pub duration_mins: u32, // 4 (Arcade) or 20 (Classic 2000s applet)
    pub sudden_death: bool,
    pub auto_return_lobby: bool,
    pub seats: Vec<SeatConfig>,
    pub chat: Vec<ChatMessage>,
    next_seat_id: u32,
}

impl RoomState {
    pub fn default_for_profile(
        profile: &UserProfile,
        atlas: &mut SpriteAtlas,
        doc: &Document,
    ) -> Self {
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
        let mut room = Self {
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
        for _ in 0..3 {
            room.add_bot(atlas, doc);
        }
        room
    }

    pub fn next_free_suit(&self) -> SuitColor {
        let used: HashSet<[u8; 3]> = self.seats.iter().map(|s| s.suit.primary).collect();
        for i in 0..SUIT_PRESETS.len() {
            let cand = default_seat_suit(i);
            if !used.contains(&cand.primary) {
                return cand;
            }
        }
        default_seat_suit(self.seats.len())
    }

    pub fn add_bot(&mut self, atlas: &mut SpriteAtlas, doc: &Document) {
        if self.seats.len() >= self.max_players {
            return;
        }
        let suit = self.next_free_suit();
        let prefix = match self.difficulty {
            Difficulty::Ruthless => "Ruthless Bot",
            Difficulty::Smart => "Smart Bot",
            Difficulty::Classic => "Classic Bot",
        };
        let mut num = 2usize;
        while self.seats.iter().any(|s| s.name == format!("{prefix} {num}")) {
            num += 1;
        }
        let bot_name = format!("{prefix} {num}");
        let seat_id = self.next_seat_id;
        self.next_seat_id += 1;
        let face = bot_face_preset(self.seats.len());
        self.seats.push(SeatConfig {
            id: seat_id,
            name: bot_name.clone(),
            is_bot: true,
            is_host: false,
            local_player_index: None,
            difficulty: self.difficulty,
            suit: suit.clone(),
            face,
        });
        self.push_chat(true, None, format!("{bot_name} joined."));
        atlas.ensure_robot_set(doc, &suit);
    }

    pub fn add_local_p2(&mut self, atlas: &mut SpriteAtlas, doc: &Document) {
        if self.seats.len() >= self.max_players {
            return;
        }
        if self.seats.iter().any(|s| s.local_player_index == Some(1)) {
            return;
        }
        let suit = self.next_free_suit();
        let seat_id = self.next_seat_id;
        self.next_seat_id += 1;
        self.seats.push(SeatConfig {
            id: seat_id,
            name: "Player 2".into(),
            is_bot: false,
            is_host: false,
            local_player_index: Some(1),
            difficulty: self.difficulty,
            suit: suit.clone(),
            face: bot_face_preset(1),
        });
        self.push_chat(true, None, "Player 2 (WASD + Shift/E) joined.".into());
        atlas.ensure_robot_set(doc, &suit);
    }

    pub fn remove_seat(&mut self, seat_id: u32) {
        if let Some(pos) = self.seats.iter().position(|s| s.id == seat_id && !s.is_host) {
            let removed = self.seats.remove(pos);
            self.push_chat(true, None, format!("{} left the room.", removed.name));
        }
    }

    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        self.difficulty = difficulty;
        for s in &mut self.seats {
            if s.is_bot {
                s.difficulty = difficulty;
            }
        }
    }

    pub fn cycle_bot_face(&mut self, seat_idx: usize) -> bool {
        let mut rng = Rng::from_entropy();
        if let Some(seat) = self.seats.get_mut(seat_idx) {
            if !seat.is_host {
                seat.face = FaceConfig {
                    top: rng.gen_range(FACE_COUNT as usize) as u8,
                    mid: rng.gen_range(FACE_COUNT as usize) as u8,
                    bot: rng.gen_range(FACE_COUNT as usize) as u8,
                };
                return true;
            }
        }
        false
    }

    pub fn cycle_bot_suit(
        &mut self,
        seat_idx: usize,
        atlas: &mut SpriteAtlas,
        doc: &Document,
    ) -> bool {
        let new_suit = self.seats.get_mut(seat_idx).and_then(|seat| {
            if seat.is_host {
                return None;
            }
            let cur_i = SUIT_PRESETS
                .iter()
                .position(|(_, h)| h.eq_ignore_ascii_case(&seat.suit.hex))
                .unwrap_or(0);
            let next = default_seat_suit((cur_i + 1) % SUIT_PRESETS.len());
            seat.suit = next.clone();
            Some(next)
        });
        if let Some(suit) = new_suit {
            atlas.ensure_robot_set(doc, &suit);
            true
        } else {
            false
        }
    }

    pub fn sync_host_profile(&mut self, profile: &UserProfile, wanted_suit: &SuitColor) {
        if let Some(host) = self.seats.first_mut() {
            let old_suit = host.suit.clone();
            host.name = profile.name.clone();
            host.face = profile.face;
            host.suit = wanted_suit.clone();
            for seat in self.seats.iter_mut().skip(1) {
                if seat.suit.primary == wanted_suit.primary {
                    seat.suit = old_suit.clone();
                }
            }
        }
    }

    pub fn push_chat(&mut self, is_system: bool, author: Option<String>, text: String) {
        self.chat.push(ChatMessage {
            is_system,
            author,
            text,
            time: now_time_string(),
        });
        if self.chat.len() > 60 {
            self.chat.remove(0);
        }
    }
}

/// Encapsulated Character Lab editor draft state.
pub struct LabDraft {
    pub name: String,
    pub suit_hex: String,
    pub face: FaceConfig,
}

impl LabDraft {
    pub fn from_profile(profile: &UserProfile) -> Self {
        Self {
            name: profile.name.clone(),
            suit_hex: profile.suit_hex.clone(),
            face: profile.face,
        }
    }

    pub fn step_part(&mut self, part: &str, delta: i32) {
        let step = |cur: u8| -> u8 { ((cur as i32 + delta).rem_euclid(FACE_COUNT as i32)) as u8 };
        match part {
            "top" => self.face.top = step(self.face.top),
            "mid" => self.face.mid = step(self.face.mid),
            "bot" => self.face.bot = step(self.face.bot),
            _ => {}
        }
    }

    pub fn randomize_face(&mut self) {
        let mut rng = Rng::from_entropy();
        self.face = FaceConfig {
            top: rng.gen_range(FACE_COUNT as usize) as u8,
            mid: rng.gen_range(FACE_COUNT as usize) as u8,
            bot: rng.gen_range(FACE_COUNT as usize) as u8,
        };
    }

    pub fn randomize_all(&mut self) {
        self.randomize_face();
        let mut rng = Rng::from_entropy();
        self.suit_hex = SUIT_PRESETS[rng.gen_range(SUIT_PRESETS.len())].1.to_string();
    }

    pub fn commit_to_profile(self, profile: &mut UserProfile) {
        let clean = self.name.trim();
        if !clean.is_empty() {
            profile.name = clean.to_string();
        }
        profile.suit_hex = self.suit_hex;
        profile.face = self.face.normalized();
        profile.save();
    }
}
