use crate::config::{PowerUpType, Tile, GRID_H, GRID_W};
use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapId {
    Standard,
    OnePassage,
    Walls,
    Hearts,
}

impl MapId {
    pub const ALL: [MapId; 4] = [
        MapId::Standard,
        MapId::OnePassage,
        MapId::Walls,
        MapId::Hearts,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            MapId::Standard => "standard",
            MapId::OnePassage => "one-passage",
            MapId::Walls => "walls",
            MapId::Hearts => "hearts",
        }
    }

    pub fn from_slug(s: &str) -> Self {
        match s {
            "one-passage" => MapId::OnePassage,
            "walls" => MapId::Walls,
            "hearts" => MapId::Hearts,
            _ => MapId::Standard,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            MapId::Standard => "Standard",
            MapId::OnePassage => "One Passage",
            MapId::Walls => "Walls",
            MapId::Hearts => "Hearts",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            MapId::Standard => "A standard map.",
            MapId::OnePassage => "Only one gap connects the two sides.",
            MapId::Walls => "Extra walls block the routes around the edges.",
            MapId::Hearts => "Two extra hearts sit on the center line.",
        }
    }

    pub fn preview_seed(self) -> u32 {
        match self {
            MapId::Standard => 101,
            MapId::OnePassage => 202,
            MapId::Walls => 303,
            MapId::Hearts => 404,
        }
    }

    pub fn block_density(self) -> f64 {
        match self {
            MapId::Standard => 0.62,
            MapId::OnePassage => 0.60,
            MapId::Walls => 0.58,
            MapId::Hearts => 0.58,
        }
    }

    /// Exact indestructible gray metal wall placement verified pixel-for-pixel from teslatron.se
    pub fn is_wall(self, x: usize, y: usize) -> bool {
        match self {
            MapId::Standard => x % 2 == 1 && y % 2 == 1,
            MapId::OnePassage => {
                if x % 2 == 1 && y % 2 == 1 {
                    return true;
                }
                if x == 6 && (y <= 3 || y >= 7) {
                    return true;
                }
                (x == 7 && y == 4) || (x == 5 && y == 6)
            }
            MapId::Walls => {
                if x % 2 == 1 && y % 2 == 1 {
                    return true;
                }
                if (x == 1 || x == 11) && (1..=9).contains(&y) {
                    return true;
                }
                if (y == 1 || y == 9) && ((3..=5).contains(&x) || (7..=9).contains(&x)) {
                    return true;
                }
                false
            }
            MapId::Hearts => {
                if y == 5 {
                    return x % 2 == 1;
                }
                if matches!(y, 1 | 3 | 7 | 9) {
                    return (1..=5).contains(&x) || (7..=11).contains(&x);
                }
                false
            }
        }
    }

    pub fn preset_powerups(self) -> Vec<(i32, i32, PowerUpType)> {
        match self {
            MapId::Hearts => vec![
                (6, 2, PowerUpType::Heart),
                (6, 8, PowerUpType::Heart),
            ],
            _ => Vec::new(),
        }
    }
}

pub fn is_safe_spawn_tile(x: usize, y: usize) -> bool {
    // Top-left (0,0) L-escape
    if matches!((x, y), (0, 0) | (1, 0) | (2, 0) | (0, 1) | (0, 2)) {
        return true;
    }
    // Bottom-right (12,10)
    if matches!((x, y), (12, 10) | (11, 10) | (10, 10) | (12, 9) | (12, 8)) {
        return true;
    }
    // Bottom-left (0,10)
    if matches!((x, y), (0, 10) | (1, 10) | (2, 10) | (0, 9) | (0, 8)) {
        return true;
    }
    // Top-right (12,0)
    if matches!((x, y), (12, 0) | (11, 0) | (10, 0) | (12, 1) | (12, 2)) {
        return true;
    }
    // Center (6,6)
    matches!((x, y), (6, 6) | (6, 5) | (6, 4) | (5, 6) | (7, 6))
}

#[derive(Debug, Clone)]
pub struct Grid {
    pub map_id: MapId,
    pub tiles: [[Tile; GRID_W]; GRID_H],
    pub pop_effects: Vec<PopEffect>,
}

#[derive(Debug, Clone)]
pub struct PopEffect {
    pub x: i32,
    pub y: i32,
    pub timer: f64,
    pub duration: f64,
}

impl Grid {
    pub fn generate(map_id: MapId, rng: &mut Rng) -> Self {
        let presets = map_id.preset_powerups();
        let mut tiles = [[Tile::Floor; GRID_W]; GRID_H];

        for y in 0..GRID_H {
            for x in 0..GRID_W {
                let is_preset = presets.iter().any(|&(px, py, _)| px == x as i32 && py == y as i32);
                if map_id.is_wall(x, y) {
                    tiles[y][x] = Tile::Wall;
                } else if is_safe_spawn_tile(x, y) || is_preset {
                    tiles[y][x] = Tile::Floor;
                } else if rng.next_f64() < map_id.block_density() {
                    tiles[y][x] = Tile::Block;
                } else {
                    tiles[y][x] = Tile::Floor;
                }
            }
        }

        Self {
            map_id,
            tiles,
            pop_effects: Vec::new(),
        }
    }

    pub fn in_bounds(x: i32, y: i32) -> bool {
        x >= 0 && x < GRID_W as i32 && y >= 0 && y < GRID_H as i32
    }

    pub fn get(&self, x: i32, y: i32) -> Tile {
        if !Self::in_bounds(x, y) {
            return Tile::Wall;
        }
        self.tiles[y as usize][x as usize]
    }

    pub fn set(&mut self, x: i32, y: i32, tile: Tile) {
        if Self::in_bounds(x, y) {
            self.tiles[y as usize][x as usize] = tile;
        }
    }

    pub fn is_solid(&self, x: i32, y: i32) -> bool {
        matches!(self.get(x, y), Tile::Wall | Tile::Block)
    }

    pub fn destroy_block(&mut self, x: i32, y: i32) -> bool {
        if self.get(x, y) == Tile::Block {
            self.set(x, y, Tile::Floor);
            self.pop_effects.push(PopEffect {
                x,
                y,
                timer: crate::config::BLOCK_POP_DURATION,
                duration: crate::config::BLOCK_POP_DURATION,
            });
            return true;
        }
        false
    }

    pub fn update(&mut self, dt: f64) {
        for pop in &mut self.pop_effects {
            pop.timer -= dt;
        }
        self.pop_effects.retain(|p| p.timer > 0.0);
    }
}
