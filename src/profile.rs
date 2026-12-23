use serde::{Deserialize, Serialize};

use crate::config::{
    FaceConfig, SuitColor, FACE_COUNT, GUEST_ADJECTIVES, GUEST_ANIMALS, SUIT_PRESETS,
};
use crate::rng::Rng;

const STORAGE_KEY: &str = "teslatron_rust_profile_v2";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfileStats {
    pub matches: u32,
    pub wins: u32,
    pub eliminations: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub name: String,
    pub suit_hex: String,
    pub face: FaceConfig,
    pub sound_enabled: bool,
    pub stats: ProfileStats,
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
            face: FaceConfig::matched(f_idx),
            sound_enabled: true,
            stats: ProfileStats::default(),
        }
    }

    pub fn load() -> Self {
        if let Some(win) = web_sys::window() {
            if let Ok(Some(storage)) = win.local_storage() {
                if let Ok(Some(raw)) = storage.get_item(STORAGE_KEY) {
                    if let Ok(mut parsed) = serde_json::from_str::<UserProfile>(&raw) {
                        parsed.face = parsed.face.normalized();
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
        SuitColor::from_hex(&self.suit_hex, label)
    }

    pub fn record_match(&mut self, won: bool, eliminations: u32) {
        self.stats.matches += 1;
        if won {
            self.stats.wins += 1;
        }
        self.stats.eliminations += eliminations;
        self.save();
    }
}
