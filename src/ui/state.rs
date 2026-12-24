use std::collections::HashSet;

use web_sys::{Document, Element, HtmlCanvasElement};

use crate::config::{
    bot_face_preset, default_seat_suit, Difficulty, FaceConfig, SuitColor, FACE_COUNT,
    SUIT_PRESETS, VISOR_PRESETS,
};
// [CUSTOM FEATURE] Toggleable lobby custom mutators & arcade polish
use crate::custom::CustomRules;
use crate::entities::SeatConfig;
use crate::maps::{MapId, MapVoteBox, MapVoteOutcome};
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
    /// [CUSTOM FEATURE] Settings & Controls screen (universal gamepad detection + custom hotkeys).
    Settings,
    /// [CUSTOM FEATURE] Internal Teslatron History, Lore & Creators Wiki.
    Wiki,
    InGame,
}

/// [CUSTOM FEATURE] Navigation chapters inside the internal Teslatron Wiki.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WikiSection {
    Overview,
    ClassicVsModern,
    Creators,
    Specs,
    MapsRanks,
    Trivia,
}

impl WikiSection {
    pub fn from_slug(s: &str) -> Self {
        match s {
            "features" => Self::ClassicVsModern,
            "creators" => Self::Creators,
            "specs" => Self::Specs,
            "maps" => Self::MapsRanks,
            "trivia" => Self::Trivia,
            _ => Self::Overview,
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::ClassicVsModern => "features",
            Self::Creators => "creators",
            Self::Specs => "specs",
            Self::MapsRanks => "maps",
            Self::Trivia => "trivia",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Story, Premise & History",
            Self::ClassicVsModern => "Classic vs. Modern",
            Self::Creators => "Creators, Credits & License",
            Self::Specs => "Mechanics & Art Specs",
            Self::MapsRanks => "Arenas & Ranks",
            Self::Trivia => "Glitches & Lore",
        }
    }

    pub const ALL: [Self; 6] = [
        Self::Overview,
        Self::ClassicVsModern,
        Self::Creators,
        Self::Specs,
        Self::MapsRanks,
        Self::Trivia,
    ];
}

/// Snapshot of a navigable UI page (top-level view plus active Wiki chapter).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavEntry {
    pub view: View,
    pub wiki_section: WikiSection,
}

impl NavEntry {
    pub fn new(view: View, wiki_section: WikiSection) -> Self {
        Self { view, wiki_section }
    }
}

/// [CUSTOM FEATURE] Active live-capture target while rebinding a keyboard hotkey or gamepad button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RebindTarget {
    Keyboard(String),
    Gamepad(String),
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

/// Encapsulated Match Lobby state, seat management, and map voting ballot box.
pub struct RoomState {
    pub map_id: MapId,
    pub map_votes: MapVoteBox,
    pub active_voter_seat_id: u32,
    pub max_players: usize,
    pub difficulty: Difficulty,
    pub duration_mins: u32, // 4 (Arcade) or 20 (Classic 2000s applet)
    pub sudden_death: bool,
    /// [CUSTOM FEATURE] Toggleable custom mutators (Bomb Kick, Hyper Loot, Mega Start, Arcade Polish).
    pub custom_rules: CustomRules,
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
            difficulty: Difficulty::Normal,
            suit: host_suit,
            face: profile.face,
        };
        let mut room = Self {
            map_id: MapId::Standard,
            map_votes: MapVoteBox::new(),
            active_voter_seat_id: 1,
            max_players: 4,
            difficulty: Difficulty::Normal,
            duration_mins: 4,
            sudden_death: true,
            custom_rules: CustomRules::default(),
            seats: vec![host],
            chat: vec![ChatMessage {
                is_system: true,
                author: None,
                text: format!("{} opened the room.", profile.name),
                time: now_time_string(),
            }],
            next_seat_id: 2,
        };
        // Start with a varied lineup of Normal, Hard, and Master bots so matches are immediately engaging
        for diff in [Difficulty::Normal, Difficulty::Hard, Difficulty::Master] {
            room.add_bot_with_difficulty(diff, atlas, doc);
        }
        room
    }

    pub fn is_pure_classic(&self) -> bool {
        self.custom_rules == CustomRules::pure_classic()
    }

    pub fn vote_map_pool(&self) -> &'static [MapId] {
        if self.is_pure_classic() {
            &MapId::CLASSIC
        } else {
            &MapId::ALL
        }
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
        let diff = self.difficulty;
        self.add_bot_with_difficulty(diff, atlas, doc);
    }

    pub fn add_bot_with_difficulty(
        &mut self,
        difficulty: Difficulty,
        atlas: &mut SpriteAtlas,
        doc: &Document,
    ) {
        if self.seats.len() >= self.max_players {
            return;
        }
        let suit = self.next_free_suit();
        let seat_num = self.seats.len() + 1;
        let bot_name = format!("{} {seat_num}", difficulty.bot_prefix());
        let seat_id = self.next_seat_id;
        self.next_seat_id += 1;
        let face = bot_face_preset(self.seats.len());
        self.seats.push(SeatConfig {
            id: seat_id,
            name: bot_name.clone(),
            is_bot: true,
            is_host: false,
            local_player_index: None,
            difficulty,
            suit: suit.clone(),
            face,
        });
        self.push_chat(
            true,
            None,
            format!("{bot_name} ({}) joined.", difficulty.badge_label()),
        );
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

    pub fn set_max_players(&mut self, max_players: usize) {
        self.max_players = max_players.clamp(2, 5);
        if self.seats.len() > self.max_players {
            self.seats.truncate(self.max_players);
        }
        self.sync_vote_seats();
    }

    pub fn remove_seat(&mut self, seat_id: u32) {
        if let Some(pos) = self.seats.iter().position(|s| s.id == seat_id && !s.is_host) {
            let removed = self.seats.remove(pos);
            self.map_votes.clear_seat(seat_id);
            self.sync_vote_seats();
            self.push_chat(true, None, format!("{} left the room.", removed.name));
        }
    }

    fn refresh_bot_names(&mut self) {
        for (idx, seat) in self.seats.iter_mut().enumerate() {
            if seat.is_bot {
                seat.name = format!("{} {}", seat.difficulty.bot_prefix(), idx + 1);
            }
        }
    }

    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        self.difficulty = difficulty;
        for s in &mut self.seats {
            if s.is_bot {
                s.difficulty = difficulty;
            }
        }
        self.refresh_bot_names();
    }

    pub fn set_mixed_difficulty(&mut self) {
        let lineup = [
            Difficulty::Normal,
            Difficulty::Hard,
            Difficulty::Master,
            Difficulty::Easy,
        ];
        let mut bi = 0usize;
        for s in &mut self.seats {
            if s.is_bot {
                s.difficulty = lineup[bi % lineup.len()];
                bi += 1;
            }
        }
        self.difficulty = Difficulty::Hard;
        self.refresh_bot_names();
        self.push_chat(true, None, "Bot AI set to Mixed levels (Lv.1–Lv.4).".into());
    }

    pub fn cycle_bot_difficulty(&mut self, seat_idx: usize) -> bool {
        let Some(seat) = self.seats.get_mut(seat_idx) else {
            return false;
        };
        if !seat.is_bot {
            return false;
        }
        let next = seat.difficulty.next();
        seat.difficulty = next;
        self.refresh_bot_names();
        true
    }

    /// Returns `Some(d)` if every bot in the room shares difficulty `d`, or `None` if mixed.
    pub fn uniform_bot_difficulty(&self) -> Option<Difficulty> {
        let mut iter = self.seats.iter().filter(|s| s.is_bot).map(|s| s.difficulty);
        let first = iter.next()?;
        if iter.all(|d| d == first) {
            Some(first)
        } else {
            None
        }
    }

    /// Returns the highest bot AI difficulty present in the room for Arena Rating rewards.
    pub fn effective_match_difficulty(&self) -> Difficulty {
        self.seats
            .iter()
            .filter(|s| s.is_bot)
            .map(|s| s.difficulty)
            .max()
            .unwrap_or(self.difficulty)
    }

    /// [CUSTOM FEATURE] Toggles an individual custom mutator or resets to pure classic 2002 rules.
    pub fn toggle_custom_rule(&mut self, rule: &str) {
        match rule {
            "kick" => {
                self.custom_rules.kick_bombs = !self.custom_rules.kick_bombs;
                self.push_chat(
                    true,
                    None,
                    format!(
                        "[CUSTOM] Bomb Kick {}.",
                        if self.custom_rules.kick_bombs { "ON" } else { "OFF" }
                    ),
                );
            }
            "loot" => {
                self.custom_rules.hyper_loot = !self.custom_rules.hyper_loot;
                self.push_chat(
                    true,
                    None,
                    format!(
                        "[CUSTOM] Hyper Loot (2x drops) {}.",
                        if self.custom_rules.hyper_loot { "ON" } else { "OFF" }
                    ),
                );
            }
            "mega" => {
                self.custom_rules.mega_start = !self.custom_rules.mega_start;
                self.push_chat(
                    true,
                    None,
                    format!(
                        "[CUSTOM] Mega Start (3 Bombs / 4 Range / 3 Speed) {}.",
                        if self.custom_rules.mega_start { "ON" } else { "OFF" }
                    ),
                );
            }
            "polish" => {
                self.custom_rules.arcade_polish = !self.custom_rules.arcade_polish;
                self.push_chat(
                    true,
                    None,
                    format!(
                        "[CUSTOM] Callouts, Bot Banter & Quick Taunts {}.",
                        if self.custom_rules.arcade_polish { "ON" } else { "OFF" }
                    ),
                );
            }
            "classic" => {
                self.custom_rules = CustomRules::pure_classic();
                self.push_chat(true, None, "Pure Classic 2002 rules active (all custom features OFF).".into());
            }
            _ => {}
        }
    }

    pub fn toggle_vote_for_active(&mut self, map: MapId) {
        self.sync_vote_seats();
        let voter_id = self.active_voter_seat_id;
        let voter_name = self
            .seats
            .iter()
            .find(|s| s.id == voter_id)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Host".into());
        match self.map_votes.toggle_vote(voter_id, map) {
            Some(chosen) => {
                self.push_chat(true, None, format!("{voter_name} voted for {}.", chosen.name()));
            }
            None => {
                self.push_chat(true, None, format!("{voter_name} cleared their map vote."));
            }
        }
    }

    pub fn bots_cast_votes(&mut self) {
        let mut rng = Rng::from_entropy();
        let pool = self.vote_map_pool();
        let mut voted_count = 0usize;
        for seat in &self.seats {
            if seat.is_bot {
                let pick = pool[rng.gen_range(pool.len())];
                self.map_votes.set_vote(seat.id, pick);
                voted_count += 1;
            }
        }
        if voted_count > 0 {
            self.push_chat(
                true,
                None,
                format!("{} bot{} cast map votes.", voted_count, if voted_count == 1 { "" } else { "s" }),
            );
        }
    }

    pub fn clear_map_votes(&mut self) {
        if self.map_votes.total_votes() > 0 {
            self.map_votes.clear_all();
            self.push_chat(true, None, "Map votes cleared — Random map active.".into());
        }
    }

    pub fn resolve_match_map(&mut self) -> MapVoteOutcome {
        self.sync_vote_seats();
        let mut rng = Rng::from_entropy();
        let outcome = self.map_votes.resolve_with_pool(&mut rng, self.vote_map_pool());
        self.map_id = outcome.map_id();
        let era_tag = if self.map_id.is_custom() {
            " [Modern]"
        } else {
            " [Classic]"
        };
        match outcome {
            MapVoteOutcome::Random(m) => {
                self.push_chat(
                    true,
                    None,
                    format!("No votes — random map selected: {}{era_tag}!", m.name()),
                );
            }
            MapVoteOutcome::Winner(m, n) => {
                self.push_chat(
                    true,
                    None,
                    format!(
                        "Map vote winner: {}{era_tag} ({n} vote{}).",
                        m.name(),
                        if n == 1 { "" } else { "s" }
                    ),
                );
            }
            MapVoteOutcome::TieBreak(m, n) => {
                self.push_chat(
                    true,
                    None,
                    format!("Map vote tie-break ({n} each) — selected: {}{era_tag}!", m.name()),
                );
            }
        }
        outcome
    }

    pub fn vote_summary_label(&self) -> String {
        let (best, leaders) = self.map_votes.leaders();
        if best == 0 || leaders.is_empty() {
            "Random Map (0 votes)".to_string()
        } else if leaders.len() == 1 {
            format!(
                "{} ({best} vote{})",
                leaders[0].name(),
                if best == 1 { "" } else { "s" }
            )
        } else {
            let names: Vec<&str> = leaders.iter().map(|m| m.name()).collect();
            format!("Tie: {} ({best} each)", names.join(" / "))
        }
    }

    pub fn sync_vote_seats(&mut self) {
        let valid_ids: Vec<u32> = self.seats.iter().map(|s| s.id).collect();
        self.map_votes.retain_seats(&valid_ids);
        if !valid_ids.contains(&self.active_voter_seat_id) {
            self.active_voter_seat_id = self.seats.first().map(|s| s.id).unwrap_or(1);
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
            let old_suit = SuitColor::from_hex(&host.suit.hex, &host.suit.label);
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
    /// [CUSTOM FEATURE] Helmet face glass (visor) RGB hex draft.
    pub visor_hex: String,
    pub face: FaceConfig,
}

impl LabDraft {
    pub fn from_profile(profile: &UserProfile) -> Self {
        Self {
            name: profile.name.clone(),
            suit_hex: profile.suit_hex.clone(),
            visor_hex: profile.visor_hex.clone(),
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
        self.visor_hex = VISOR_PRESETS[rng.gen_range(VISOR_PRESETS.len())].1.to_string();
    }

    pub fn commit_to_profile(self, profile: &mut UserProfile) {
        let clean = self.name.trim();
        if !clean.is_empty() {
            profile.name = clean.to_string();
        }
        profile.suit_hex = self.suit_hex;
        profile.visor_hex = self.visor_hex;
        profile.face = self.face.normalized();
        profile.save();
    }
}
