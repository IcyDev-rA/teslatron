use serde::{Deserialize, Serialize};

use crate::config::{
    default_visor_hex, Difficulty, FaceConfig, SuitColor, DEFAULT_VISOR_HEX, FACE_COUNT,
    GUEST_ADJECTIVES, GUEST_ANIMALS, SUIT_PRESETS,
};
// [CUSTOM FEATURE] Persisted keyboard & gamepad bindings
use crate::input::ControlBindings;
use crate::rng::Rng;

const STORAGE_KEY: &str = "teslatron_rust_profile_v2";

fn default_rating() -> i32 {
    1000
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileStats {
    pub matches: u32,
    pub wins: u32,
    pub eliminations: u32,
    #[serde(default = "default_rating")]
    pub rating: i32,
    #[serde(default)]
    pub win_streak: u32,
    #[serde(default)]
    pub best_streak: u32,
}

impl Default for ProfileStats {
    fn default() -> Self {
        Self {
            matches: 0,
            wins: 0,
            eliminations: 0,
            rating: 1000,
            win_streak: 0,
            best_streak: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub name: String,
    pub suit_hex: String,
    /// [CUSTOM FEATURE] Customizable robot suit face glass (helmet visor) RGB hex.
    #[serde(default = "default_visor_hex")]
    pub visor_hex: String,
    pub face: FaceConfig,
    pub sound_enabled: bool,
    pub stats: ProfileStats,
    /// [CUSTOM FEATURE] Customizable keyboard hotkeys & universal gamepad bindings.
    #[serde(default)]
    pub controls: ControlBindings,
}

impl UserProfile {
    pub fn random() -> Self {
        let mut rng = Rng::from_entropy();
        let adj = GUEST_ADJECTIVES[rng.gen_range(GUEST_ADJECTIVES.len())];
        let animal = GUEST_ANIMALS[rng.gen_range(GUEST_ANIMALS.len())];
        let f_idx = rng.gen_range(FACE_COUNT as usize) as u8;
        Self {
            name: format!("{adj} {animal}"),
            suit_hex: SUIT_PRESETS[0].1.to_string(),
            visor_hex: DEFAULT_VISOR_HEX.to_string(),
            face: FaceConfig::matched(f_idx),
            sound_enabled: true,
            stats: ProfileStats::default(),
            controls: ControlBindings::default(),
        }
    }

    pub fn load() -> Self {
        if let Some(win) = web_sys::window() {
            if let Ok(Some(storage)) = win.local_storage() {
                if let Ok(Some(raw)) = storage.get_item(STORAGE_KEY) {
                    if let Ok(mut parsed) = serde_json::from_str::<UserProfile>(&raw) {
                        parsed.face = parsed.face.normalized();
                        if parsed.stats.rating <= 0 {
                            parsed.stats.rating = 1000;
                        }
                        return parsed;
                    }
                }
            }
        }
        let fresh = Self::random();
        fresh.save();
        fresh
    }

    pub fn save(&self) {
        if let Some(win) = web_sys::window() {
            if let Ok(Some(storage)) = win.local_storage() {
                if let Ok(raw) = serde_json::to_string(self) {
                    let _ = storage.set_item(STORAGE_KEY, &raw);
                }
            }
        }
    }

    pub fn suit_color(&self) -> SuitColor {
        let label = SUIT_PRESETS
            .iter()
            .find(|(_, hex)| hex.eq_ignore_ascii_case(&self.suit_hex))
            .map(|(lbl, _)| *lbl)
            .unwrap_or("Custom");
        SuitColor::from_hex_and_visor(&self.suit_hex, label, &self.visor_hex)
    }

    pub fn record_match(&mut self, won: bool, eliminations: u32, diff: Difficulty) -> i32 {
        self.stats.matches += 1;
        self.stats.eliminations += eliminations;
        let delta = if won {
            self.stats.wins += 1;
            self.stats.win_streak += 1;
            if self.stats.win_streak > self.stats.best_streak {
                self.stats.best_streak = self.stats.win_streak;
            }
            let base = match diff {
                Difficulty::Easy => 35,
                Difficulty::Normal => 55,
                Difficulty::Hard => 80,
                Difficulty::Master => 115,
            };
            let streak_bonus = ((self.stats.win_streak.saturating_sub(1)) as i32 * 8).min(40);
            base + (eliminations as i32) * 10 + streak_bonus
        } else {
            self.stats.win_streak = 0;
            -18 + (eliminations as i32) * 8
        };
        self.stats.rating = (self.stats.rating + delta).max(600);
        self.save();
        delta
    }
}
