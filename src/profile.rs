use serde::{Deserialize, Serialize};

use crate::config::{
    avatar_preset, palette_by_id, AvatarRecipe, Palette, GUEST_ADJECTIVES, GUEST_ANIMALS,
};
use crate::rng::Rng;

const STORAGE_KEY: &str = "teslatron_rust_profile_v1";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfileStats {
    pub matches: u32,
    pub wins: u32,
    pub eliminations: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub name: String,
    pub preferred_color: String,
    pub avatar: AvatarRecipe,
    pub sound_enabled: bool,
    pub stats: ProfileStats,
}

impl UserProfile {
    pub fn random() -> Self {
        let mut rng = Rng::from_entropy();
        let adj = GUEST_ADJECTIVES[rng.gen_range(GUEST_ADJECTIVES.len())];
        let animal = GUEST_ANIMALS[rng.gen_range(GUEST_ANIMALS.len())];
        let avatar = avatar_preset(rng.gen_range(8));
        Self {
            name: format!("{adj} {animal}"),
            preferred_color: "green".into(),
            avatar,
            sound_enabled: true,
            stats: ProfileStats::default(),
        }
    }

    pub fn load() -> Self {
        if let Some(win) = web_sys::window() {
            if let Ok(Some(storage)) = win.local_storage() {
                if let Ok(Some(raw)) = storage.get_item(STORAGE_KEY) {
                    if let Ok(parsed) = serde_json::from_str::<UserProfile>(&raw) {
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

    pub fn preferred_palette(&self) -> Palette {
        palette_by_id(&self.preferred_color)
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
