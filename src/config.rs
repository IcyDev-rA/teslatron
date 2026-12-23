use serde::{Deserialize, Serialize};

pub const GRID_W: usize = 13;
pub const GRID_H: usize = 11;

/// Native retro pixel-art tile grid size (33x33 matching original Ninja Games / teslatron.se)
pub const SPRITE_PX: u32 = 33;

/// Rendered tile size on the main arena canvas (55px -> 715x605)
pub const TILE_SIZE: f64 = 55.0;
pub const GAME_WIDTH: u32 = (GRID_W as u32) * 55;
pub const GAME_HEIGHT: u32 = (GRID_H as u32) * 55;

pub const MATCH_DURATION: f64 = 4.0 * 60.0;
pub const COUNTDOWN_SECONDS: f64 = 3.0;
pub const GO_DISPLAY_SECONDS: f64 = 1.0;
pub const NAMEPLATE_SECONDS: f64 = 2.8;
pub const BOMB_FUSE: f64 = 2.5;
pub const CHAIN_DELAY: f64 = 0.065;
pub const EXPLOSION_DURATION: f64 = 0.52;
pub const INVULNERABILITY_DURATION: f64 = 2.0;
pub const VICTORY_RETURN_DELAY: f64 = 4.0;
pub const BLOCK_POP_DURATION: f64 = 0.28;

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
pub const HITBOX_RADIUS: f64 = 0.34;
pub const CORNER_ASSIST: f64 = 0.36;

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

    pub fn index(self) -> usize {
        match self {
            Direction::Down => 0,
            Direction::Up => 1,
            Direction::Left => 2,
            Direction::Right => 3,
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

impl PowerUpType {
    pub fn as_str(self) -> &'static str {
        match self {
            PowerUpType::Bomb => "bomb",
            PowerUpType::Lightning => "lightning",
            PowerUpType::Boot => "boot",
            PowerUpType::Heart => "heart",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Classic,
    Smart,
    Ruthless,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Difficulty::Classic => "classic",
            Difficulty::Smart => "smart",
            Difficulty::Ruthless => "ruthless",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Classic => "Classic",
            Difficulty::Smart => "Smart",
            Difficulty::Ruthless => "Ruthless",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "smart" => Difficulty::Smart,
            "ruthless" => Difficulty::Ruthless,
            _ => Difficulty::Classic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub id: &'static str,
    pub label: &'static str,
    pub suit: &'static str,
    pub suit_light: &'static str,
    pub suit_dark: &'static str,
    pub card_bg: &'static str,
    pub card_border: &'static str,
}

pub const PLAYER_PALETTES: [Palette; 5] = [
    Palette {
        id: "green",
        label: "Green",
        suit: "#1d9e38",
        suit_light: "#45d45e",
        suit_dark: "#106422",
        card_bg: "#1c7c34",
        card_border: "#0d441b",
    },
    Palette {
        id: "blue",
        label: "Blue",
        suit: "#1c3fe6",
        suit_light: "#4f76ff",
        suit_dark: "#0f228f",
        card_bg: "#1a2ee0",
        card_border: "#0d1980",
    },
    Palette {
        id: "red",
        label: "Red",
        suit: "#df1b1b",
        suit_light: "#ff5247",
        suit_dark: "#8c0d0d",
        card_bg: "#d81e1e",
        card_border: "#7c0f0f",
    },
    Palette {
        id: "magenta",
        label: "Magenta",
        suit: "#e81bb0",
        suit_light: "#ff66d4",
        suit_dark: "#960d71",
        card_bg: "#e81bb0",
        card_border: "#820b62",
    },
    Palette {
        id: "yellow",
        label: "Yellow",
        suit: "#e6d318",
        suit_light: "#fff666",
        suit_dark: "#9b8809",
        card_bg: "#e2d21a",
        card_border: "#7a7009",
    },
];

pub fn palette_by_id(id: &str) -> Palette {
    PLAYER_PALETTES
        .iter()
        .copied()
        .find(|p| p.id == id)
        .unwrap_or(PLAYER_PALETTES[0])
}

pub fn palette_index(id: &str) -> usize {
    PLAYER_PALETTES
        .iter()
        .position(|p| p.id == id)
        .unwrap_or(0)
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvatarRecipe {
    pub skin: String,
    pub hair_style: String,
    pub hair_color: String,
    pub eyes: String,
    pub mouth: String,
    pub shirt: String,
    pub accessory: String,
}

pub fn avatar_preset(index: usize) -> AvatarRecipe {
    let presets: [(&str, &str, &str, &str, &str, &str, &str); 8] = [
        ("#f5b855", "spiky", "#221c18", "normal", "smirk", "#d42266", "none"),
        ("#f2a83b", "slick", "#1a1a1a", "wide", "grin", "#e02424", "collar"),
        ("#f5c77e", "bun", "#f5cc27", "lashes", "smile", "#f0f4ff", "none"),
        ("#ebad4b", "crown", "#e6cf22", "shades", "flat", "#2b5ce0", "crown"),
        ("#f2c179", "tall", "#d92818", "normal", "buck", "#222222", "none"),
        ("#d88c52", "afro", "#261810", "normal", "grin", "#1da144", "none"),
        ("#f7d2a8", "mohawk", "#18a8e8", "shades", "smirk", "#6a28cc", "none"),
        ("#e8a86b", "bob", "#542818", "wide", "smile", "#e87818", "collar"),
    ];
    let p = presets[index % presets.len()];
    AvatarRecipe {
        skin: p.0.into(),
        hair_style: p.1.into(),
        hair_color: p.2.into(),
        eyes: p.3.into(),
        mouth: p.4.into(),
        shirt: p.5.into(),
        accessory: p.6.into(),
    }
}

pub const GUEST_ADJECTIVES: [&str; 16] = [
    "Chilly", "Sparky", "Turbo", "Neon", "Cosmic", "Pixel", "Volt", "Retro",
    "Zappy", "Nimble", "Static", "Mighty", "Clever", "Jolly", "Atomic", "Hyper",
];

pub const GUEST_ANIMALS: [&str; 16] = [
    "Owl", "Fox", "Badger", "Falcon", "Otter", "Lynx", "Viper", "Gecko",
    "Moose", "Panda", "Raven", "Ferret", "Walrus", "Wolf", "Beetle", "Cobra",
];

pub fn get_rank_title(wins: u32) -> &'static str {
    const RANKS: [(u32, &str); 8] = [
        (0, "Rookie Spark"),
        (1, "Circuit Cadet"),
        (3, "Volt Runner"),
        (6, "Arc Strategist"),
        (10, "Lightning Ace"),
        (18, "High Voltage"),
        (30, "Teslatron Master"),
        (50, "Teslatron God"),
    ];
    let mut title = RANKS[0].1;
    for &(min_wins, label) in &RANKS {
        if wins >= min_wins {
            title = label;
        }
    }
    title
}
