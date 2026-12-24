use serde::{Deserialize, Serialize};

pub const GRID_W: usize = 13;
pub const GRID_H: usize = 11;

/// Native retro pixel-art tile size from original graphics sheet (33x33)
pub const SPRITE_PX: u32 = 33;

/// Rendered arena canvas dimensions (66px per tile = exact 2x integer scale of 33px -> 858x726)
pub const GAME_WIDTH: u32 = (GRID_W as u32) * 66;
pub const GAME_HEIGHT: u32 = (GRID_H as u32) * 66;

/// Number of authentic faces in faces.gif (991x41, 33 columns x 30px + 1px border)
pub const FACE_COUNT: u8 = 33;

pub const MATCH_DURATION: f64 = 4.0 * 60.0;
pub const COUNTDOWN_SECONDS: f64 = 3.0;
pub const GO_DISPLAY_SECONDS: f64 = 1.0;
pub const NAMEPLATE_SECONDS: f64 = 2.8;
pub const BOMB_FUSE: f64 = 2.5;
pub const CHAIN_DELAY: f64 = 0.065;
pub const EXPLOSION_DURATION: f64 = 0.52;
pub const INVULNERABILITY_DURATION: f64 = 1.75;
pub const HURT_ZAP_DURATION: f64 = 0.60;
pub const DEATH_ANIM_DURATION: f64 = 0.80;
pub const BLOCK_POP_DURATION: f64 = 0.38;

pub const START_BOMBS: u8 = 1;
pub const MAX_BOMBS: u8 = 7;
pub const START_RANGE: u8 = 2;
pub const MAX_RANGE: u8 = 7;
pub const START_LIVES: u8 = 3;
pub const MAX_LIVES: u8 = 7;
pub const START_SPEED_LVL: u8 = 1;
pub const MAX_SPEED_LVL: u8 = 7;
pub const BASE_SPEED: f64 = 3.65;
pub const SPEED_STEP: f64 = 0.42;
/// Distance from a freshly planted bomb's tile center within which its owner can step off without snagging.
pub const BOMB_PASS_THROUGH_DIST: f64 = 0.99;
pub const CORNER_ASSIST: f64 = 0.72;
/// Precise tolerance around a half-tile seam (0.5 ± tol) required to trigger the classic half-tile block walk glitch.
pub const HALF_TILE_GLITCH_TOL: f64 = 0.045;

pub const POWERUP_DROP_CHANCE: f64 = 0.34;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Floor,
    Wall,  // Indestructible riveted gray metal block
    Block, // Destructible sparkling blue ice/energy block
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub const ALL: [Direction; 4] = [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ];

    pub fn delta(self) -> (i32, i32) {
        match self {
            Direction::Up => (0, -1),
            Direction::Down => (0, 1),
            Direction::Left => (-1, 0),
            Direction::Right => (1, 0),
        }
    }

    pub fn is_vertical(self) -> bool {
        matches!(self, Direction::Up | Direction::Down)
    }

    pub fn opposite(self) -> Direction {
        match self {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerUpType {
    Bomb,
    Lightning,
    Boot,
    Heart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
    Master,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
        Difficulty::Master,
    ];

    pub fn level(self) -> u8 {
        match self {
            Difficulty::Easy => 1,
            Difficulty::Normal => 2,
            Difficulty::Hard => 3,
            Difficulty::Master => 4,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Normal => "normal",
            Difficulty::Hard => "hard",
            Difficulty::Master => "master",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
            Difficulty::Master => "Master",
        }
    }

    pub fn badge_label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Lv.1 Easy",
            Difficulty::Normal => "Lv.2 Normal",
            Difficulty::Hard => "Lv.3 Hard",
            Difficulty::Master => "Lv.4 Master",
        }
    }

    pub fn bot_prefix(self) -> &'static str {
        match self {
            Difficulty::Easy => "Rookie Bot",
            Difficulty::Normal => "Arcade Bot",
            Difficulty::Hard => "Tactical Bot",
            Difficulty::Master => "Master Bot",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Difficulty::Easy => Difficulty::Normal,
            Difficulty::Normal => Difficulty::Hard,
            Difficulty::Hard => Difficulty::Master,
            Difficulty::Master => Difficulty::Easy,
        }
    }

    pub fn parse_or_default(s: &str) -> Self {
        s.parse().unwrap_or(Difficulty::Normal)
    }
}

impl std::str::FromStr for Difficulty {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "easy" | "classic" => Ok(Difficulty::Easy),
            "normal" | "smart" => Ok(Difficulty::Normal),
            "hard" => Ok(Difficulty::Hard),
            "master" | "ruthless" => Ok(Difficulty::Master),
            _ => Err(()),
        }
    }
}

/// Classic 2002 Ninja Games ice-blue helmet face glass palette (exact pixels in graphics.rle)
pub const DEFAULT_VISOR_HEX: &str = "#73bef7";
pub const DEFAULT_VISOR_LIGHT: [u8; 3] = [115, 190, 247];
pub const DEFAULT_VISOR_DARK: [u8; 3] = [0, 96, 147];

pub fn default_visor_hex() -> String {
    DEFAULT_VISOR_HEX.to_string()
}

fn default_visor_light() -> [u8; 3] {
    DEFAULT_VISOR_LIGHT
}

fn default_visor_dark() -> [u8; 3] {
    DEFAULT_VISOR_DARK
}

/// [CUSTOM FEATURE] 10 helmet face glass (visor) tint presets; index 0 is exact classic 2002 ice blue.
pub const VISOR_PRESETS: [(&str, &str); 10] = [
    ("Classic Ice", "#73bef7"),
    ("Cyber Cyan", "#2ee8ff"),
    ("Solar Gold", "#ffd238"),
    ("Plasma Red", "#ff3b4e"),
    ("Toxic Lime", "#48f06a"),
    ("Nova Pink", "#ff5ce1"),
    ("Ultraviolet", "#9b6bff"),
    ("Sunset Amber", "#ff8c2b"),
    ("Chrome Mirror", "#dce6f0"),
    ("Stealth Smoke", "#3b4654"),
];

/// Compute a crisp glossy 2-tone visor ramp `(light, dark)` from any custom RGB hex.
/// Preserves the exact 2002 `[115, 190, 247]` / `[0, 96, 147]` ramp for Classic Ice (`#73bef7`).
pub fn compute_visor_ramp(visor_hex: &str) -> (String, [u8; 3], [u8; 3]) {
    let raw = parse_hex_rgb(visor_hex).unwrap_or(DEFAULT_VISOR_LIGHT);
    let canonical = format!("#{:02x}{:02x}{:02x}", raw[0], raw[1], raw[2]);

    if raw == DEFAULT_VISOR_LIGHT {
        return (canonical, DEFAULT_VISOR_LIGHT, DEFAULT_VISOR_DARK);
    }

    // Keep dark smoked visors sleek without merging completely into the #000000 helmet outline
    let raw_luma = 0.299 * (raw[0] as f32) + 0.587 * (raw[1] as f32) + 0.114 * (raw[2] as f32);
    let light = if raw_luma < 44.0 {
        let lift = (44.0 - raw_luma) * 0.85;
        [
            ((raw[0] as f32) + lift).round().clamp(0.0, 255.0) as u8,
            ((raw[1] as f32) + lift).round().clamp(0.0, 255.0) as u8,
            ((raw[2] as f32) + lift).round().clamp(0.0, 255.0) as u8,
        ]
    } else {
        raw
    };

    // Deep glossy glass rim shading (matches original ice-blue glass contrast ratio ~0.46)
    let (mut dr, mut dg, mut db) = if light[0] > 185 && light[1] > 155 && light[2] < 105 {
        // Warm golden-amber shadow for gold/yellow visors
        (
            (light[0] as f32) * 0.58,
            (light[1] as f32) * 0.40,
            (light[2] as f32) * 0.22,
        )
    } else {
        // Push glass shadow slightly deeper & richer like #73bef7 -> #006093
        let max_c = light[0].max(light[1]).max(light[2]).max(1) as f32;
        let min_c = light[0].min(light[1]).min(light[2]) as f32;
        let sat = (max_c - min_c) / max_c;
        let boost_ch = |c: u8| -> f32 {
            let cf = c as f32;
            let rel = cf / max_c;
            let k = if sat > 0.15 {
                0.24 + 0.34 * rel
            } else {
                0.50
            };
            cf * k
        };
        (boost_ch(light[0]), boost_ch(light[1]), boost_ch(light[2]))
    };

    let dark_luma = 0.299 * dr + 0.587 * dg + 0.114 * db;
    if dark_luma < 18.0 {
        let add = (18.0 - dark_luma) * 0.85;
        dr += add;
        dg += add;
        db += add;
    }

    let dark = [
        dr.round().clamp(0.0, 255.0) as u8,
        dg.round().clamp(0.0, 255.0) as u8,
        db.round().clamp(0.0, 255.0) as u8,
    ];

    (canonical, light, dark)
}

/// Customizable robot suit color — works with both classic presets and any custom RGB hex!
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuitColor {
    pub label: String,
    pub hex: String,
    pub primary: [u8; 3],
    pub dark: [u8; 3],
    /// [CUSTOM FEATURE] Customizable helmet face glass (visor) color & 2-tone shading ramp
    #[serde(default = "default_visor_hex")]
    pub visor_hex: String,
    #[serde(default = "default_visor_light")]
    pub visor_light: [u8; 3],
    #[serde(default = "default_visor_dark")]
    pub visor_dark: [u8; 3],
}

impl SuitColor {
    pub fn from_hex(hex: &str, label: &str) -> Self {
        Self::from_hex_and_visor(hex, label, DEFAULT_VISOR_HEX)
    }

    /// [CUSTOM FEATURE] Build a robot suit palette with custom body color and custom helmet face glass color.
    pub fn from_hex_and_visor(hex: &str, label: &str, visor_hex: &str) -> Self {
        let raw = parse_hex_rgb(hex).unwrap_or([0x1e, 0xa3, 0x38]);

        // Lift near-black custom colors slightly so robot silhouettes never merge into their #000000 outline
        let raw_luma = 0.299 * (raw[0] as f32) + 0.587 * (raw[1] as f32) + 0.114 * (raw[2] as f32);
        let primary = if raw_luma < 74.0 {
            let lift = (74.0 - raw_luma) * 0.85;
            [
                ((raw[0] as f32) + lift).round().clamp(0.0, 255.0) as u8,
                ((raw[1] as f32) + lift).round().clamp(0.0, 255.0) as u8,
                ((raw[2] as f32) + lift).round().clamp(0.0, 255.0) as u8,
            ]
        } else {
            raw
        };

        // Perceptual 2-tone shading: SUIT_KEY_DARK covers 56% of the suit body, so keep it rich and readable
        let max_c = primary[0].max(primary[1]).max(primary[2]).max(1) as f32;
        let min_c = primary[0].min(primary[1]).min(primary[2]) as f32;
        let sat = (max_c - min_c) / max_c;
        let base_k = 0.55 + (1.0 - sat) * 0.12;

        let (mut dr, mut dg, mut db) = if primary[0] > 180 && primary[1] > 150 && primary[2] < 90 {
            // Warm yellow/gold shift so yellow shades to golden-amber instead of muddy olive-green
            (
                (primary[0] as f32) * 0.65,
                (primary[1] as f32) * 0.49,
                (primary[2] as f32) * 0.36,
            )
        } else {
            (
                (primary[0] as f32) * base_k,
                (primary[1] as f32) * base_k,
                (primary[2] as f32) * base_k,
            )
        };

        // Preserve clear contrast against the 1px pure-black sprite outline
        let dark_luma = 0.299 * dr + 0.587 * dg + 0.114 * db;
        if dark_luma < 36.0 {
            let add = (36.0 - dark_luma) * 0.80;
            dr += add;
            dg += add;
            db += add;
        }
        let dark = [
            dr.round().clamp(0.0, 255.0) as u8,
            dg.round().clamp(0.0, 255.0) as u8,
            db.round().clamp(0.0, 255.0) as u8,
        ];

        let (visor_hex, visor_light, visor_dark) = compute_visor_ramp(visor_hex);

        Self {
            label: label.to_string(),
            hex: format!("#{:02x}{:02x}{:02x}", raw[0], raw[1], raw[2]),
            primary,
            dark,
            visor_hex,
            visor_light,
            visor_dark,
        }
    }

    /// Deep shaded CSS `rgb(...)` background for Pilot Card, Lobby seats, and In-Game roster cards.
    pub fn shaded_bg(&self, factor: f32) -> String {
        format!(
            "rgb({},{},{})",
            ((self.primary[0] as f32) * factor) as u8,
            ((self.primary[1] as f32) * factor) as u8,
            ((self.primary[2] as f32) * factor) as u8,
        )
    }

    /// Unique sprite-atlas cache key combining suit primary RGB and face glass RGB.
    pub fn cache_key(&self) -> ([u8; 3], [u8; 3]) {
        (self.primary, self.visor_light)
    }
}

pub fn parse_hex_rgb(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}

/// 10 classic & vibrant preset suit colors (first 5 match the 5-player Teslatron roster)
pub const SUIT_PRESETS: [(&str, &str); 10] = [
    ("Green", "#1ea338"),
    ("Blue", "#1c52e8"),
    ("Red", "#df1b1b"),
    ("Magenta", "#e81bb0"),
    ("Yellow", "#f2d418"),
    ("Cyan", "#14b8d4"),
    ("Orange", "#f07418"),
    ("Purple", "#8e2be2"),
    ("White", "#e4ecf2"),
    ("Charcoal", "#525c66"),
];

pub fn default_seat_suit(index: usize) -> SuitColor {
    let (label, hex) = SUIT_PRESETS[index % SUIT_PRESETS.len()];
    SuitColor::from_hex(hex, label)
}

#[derive(Debug, Clone, Copy)]
pub struct SpawnPoint {
    pub x: i32,
    pub y: i32,
    pub dir: Direction,
}

/// Exact 5 spawn positions on the 13x11 arena (verified from teslatron.se)
pub const SPAWN_POINTS: [SpawnPoint; 5] = [
    SpawnPoint { x: 0, y: 0, dir: Direction::Down },
    SpawnPoint { x: 12, y: 10, dir: Direction::Up },
    SpawnPoint { x: 0, y: 10, dir: Direction::Right },
    SpawnPoint { x: 12, y: 0, dir: Direction::Left },
    SpawnPoint { x: 6, y: 6, dir: Direction::Down },
];

/// Authentic 3-part mix-and-match Ninja Games face (each index 0..33 from faces.gif)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceConfig {
    pub top: u8, // Hair / hat / forehead (y: 1..15)
    pub mid: u8, // Eyes / glasses / nose (y: 15..25)
    pub bot: u8, // Mouth / beard / chin / shirt (y: 25..40)
}

impl FaceConfig {
    pub fn matched(idx: u8) -> Self {
        let i = idx % FACE_COUNT;
        Self { top: i, mid: i, bot: i }
    }

    pub fn normalized(self) -> Self {
        Self {
            top: self.top % FACE_COUNT,
            mid: self.mid % FACE_COUNT,
            bot: self.bot % FACE_COUNT,
        }
    }
}

pub fn bot_face_preset(seat_index: usize) -> FaceConfig {
    // Classic fun Ninja Games presets for bots
    const BOT_FACES: [(u8, u8, u8); 8] = [
        (0, 0, 0),
        (5, 5, 16),
        (9, 10, 18),
        (13, 18, 13),
        (17, 17, 17),
        (3, 3, 3),
        (4, 1, 7),
        (31, 31, 31),
    ];
    let (t, m, b) = BOT_FACES[seat_index % BOT_FACES.len()];
    FaceConfig { top: t, mid: m, bot: b }
}

pub const GUEST_ADJECTIVES: [&str; 16] = [
    "Chilly", "Sparky", "Turbo", "Neon", "Cosmic", "Pixel", "Volt", "Retro",
    "Zappy", "Nimble", "Static", "Mighty", "Clever", "Jolly", "Atomic", "Hyper",
];

pub const GUEST_ANIMALS: [&str; 16] = [
    "Owl", "Fox", "Badger", "Falcon", "Otter", "Lynx", "Viper", "Gecko",
    "Moose", "Panda", "Raven", "Ferret", "Walrus", "Wolf", "Beetle", "Cobra",
];

pub struct RankTier {
    pub min_rating: i32,
    pub title: &'static str,
    pub color: &'static str,
}

/// 8-tier Arena Rating ladder culminating in the verified original #1 title: "Tesla God"
pub const RANK_TIERS: [RankTier; 8] = [
    RankTier { min_rating: 0, title: "Rookie Spark", color: "#6a7b78" },
    RankTier { min_rating: 1050, title: "Circuit Cadet", color: "#2d8a4e" },
    RankTier { min_rating: 1180, title: "Volt Runner", color: "#1c7ed6" },
    RankTier { min_rating: 1350, title: "Arc Strategist", color: "#6741d9" },
    RankTier { min_rating: 1550, title: "Lightning Ace", color: "#d9480f" },
    RankTier { min_rating: 1780, title: "High Voltage", color: "#c92a2a" },
    RankTier { min_rating: 2000, title: "Teslatron Master", color: "#b8860b" },
    RankTier { min_rating: 2250, title: "Tesla God", color: "#e6a100" },
];

pub fn get_rank_tier(rating: i32) -> &'static RankTier {
    let mut cur = &RANK_TIERS[0];
    for tier in &RANK_TIERS {
        if rating >= tier.min_rating {
            cur = tier;
        }
    }
    cur
}

pub fn next_rank_tier(rating: i32) -> Option<&'static RankTier> {
    RANK_TIERS.iter().find(|t| t.min_rating > rating)
}

/// Computes balanced Arena Rating gain/loss for a completed match.
/// Scales cleanly by bot tier with diminishing returns when far above the tier's target rating,
/// and caps losses at `-2` so losing never awards positive rating.
pub fn compute_rating_delta(
    current_rating: i32,
    won: bool,
    eliminations: u32,
    win_streak_after: u32,
    diff: Difficulty,
) -> i32 {
    let ko_count = eliminations.min(4) as i32;
    if won {
        let (base, soft_cap) = match diff {
            Difficulty::Easy => (22, 1180),
            Difficulty::Normal => (38, 1550),
            Difficulty::Hard => (58, 1950),
            Difficulty::Master => (82, 2600),
        };
        let over = (current_rating - soft_cap).max(0);
        let scaled_base = (base - over / 25).max(6);
        let streak_bonus = ((win_streak_after.saturating_sub(1)) as i32 * 5).min(20);
        let ko_bonus = ko_count * 6;
        scaled_base + ko_bonus + streak_bonus
    } else {
        let base_loss = match diff {
            Difficulty::Easy => -26,
            Difficulty::Normal => -20,
            Difficulty::Hard => -14,
            Difficulty::Master => -10,
        };
        (base_loss + ko_count * 4).min(-2)
    }
}

pub struct LegendEntry {
    pub name: &'static str,
    pub rating: i32,
    pub wins: u32,
    pub kos: u32,
    pub suit_hex: &'static str,
    pub face: (u8, u8, u8),
}

/// Classic GlobalFun / Ninja Games veteran legends remembered by the community
pub const CLASSIC_LEGENDS: [LegendEntry; 7] = [
    LegendEntry { name: "Domina", rating: 2410, wins: 142, kos: 418, suit_hex: "#e81bb0", face: (13, 13, 13) },
    LegendEntry { name: "Chuska", rating: 2290, wins: 118, kos: 356, suit_hex: "#1c3fe6", face: (5, 5, 16) },
    LegendEntry { name: "Royce Da", rating: 2085, wins: 94, kos: 289, suit_hex: "#df1b1b", face: (9, 10, 18) },
    LegendEntry { name: "CraZy4BombZ", rating: 1840, wins: 76, kos: 244, suit_hex: "#f07418", face: (17, 17, 17) },
    LegendEntry { name: "Di Di", rating: 1610, wins: 54, kos: 171, suit_hex: "#1ea338", face: (3, 3, 3) },
    LegendEntry { name: "posion", rating: 1380, wins: 31, kos: 98, suit_hex: "#1c3fe6", face: (0, 0, 0) },
    LegendEntry { name: "3DU4RDO", rating: 1120, wins: 14, kos: 47, suit_hex: "#df1b1b", face: (4, 1, 7) },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_ice_visor_preserves_exact_2002_palette() {
        let suit = SuitColor::from_hex("#1ea338", "Green");
        assert_eq!(suit.visor_hex, DEFAULT_VISOR_HEX);
        assert_eq!(suit.visor_light, DEFAULT_VISOR_LIGHT);
        assert_eq!(suit.visor_dark, DEFAULT_VISOR_DARK);

        let explicit = SuitColor::from_hex_and_visor("#1ea338", "Green", "#73BEF7");
        assert_eq!(explicit.visor_light, [115, 190, 247]);
        assert_eq!(explicit.visor_dark, [0, 96, 147]);
    }

    #[test]
    fn custom_visor_presets_and_black_produce_readable_distinct_ramps() {
        let mut keys = std::collections::HashSet::new();
        for (label, hex) in VISOR_PRESETS {
            let suit = SuitColor::from_hex_and_visor("#1ea338", label, hex);
            let light_luma = 0.299 * (suit.visor_light[0] as f32)
                + 0.587 * (suit.visor_light[1] as f32)
                + 0.114 * (suit.visor_light[2] as f32);
            let dark_luma = 0.299 * (suit.visor_dark[0] as f32)
                + 0.587 * (suit.visor_dark[1] as f32)
                + 0.114 * (suit.visor_dark[2] as f32);
            assert!(
                light_luma > dark_luma + 10.0,
                "visor preset {label} should keep crisp 2-tone contrast: light={light_luma}, dark={dark_luma}"
            );
            assert!(
                keys.insert(suit.cache_key()),
                "visor preset {label} should have a distinct sprite cache key"
            );
        }

        // Pure black custom RGB should still lift gently off the #000000 helmet outline
        let black = SuitColor::from_hex_and_visor("#1ea338", "Custom", "#000000");
        assert!(black.visor_light[0] >= 35);
        assert!(black.visor_light[0] > black.visor_dark[0]);
    }

    #[test]
    fn invalid_visor_hex_falls_back_to_classic_ice_and_cache_key_tracks_visor() {
        let fallback = SuitColor::from_hex_and_visor("#1c52e8", "Blue", "not-a-hex");
        assert_eq!(fallback.visor_hex, DEFAULT_VISOR_HEX);
        assert_eq!(fallback.visor_light, DEFAULT_VISOR_LIGHT);
        assert_eq!(fallback.visor_dark, DEFAULT_VISOR_DARK);

        let gold = SuitColor::from_hex_and_visor("#1c52e8", "Blue", "#ffd238");
        assert_eq!(fallback.primary, gold.primary);
        assert_ne!(fallback.cache_key(), gold.cache_key());
    }
}
