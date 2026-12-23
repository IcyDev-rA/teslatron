use std::collections::HashMap;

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
    // Top-left (0,0) 3-tile L-escape (matches teslatron.se)
    if matches!((x, y), (0, 0) | (1, 0) | (0, 1)) {
        return true;
    }
    // Bottom-right (12,10)
    if matches!((x, y), (12, 10) | (11, 10) | (12, 9)) {
        return true;
    }
    // Bottom-left (0,10)
    if matches!((x, y), (0, 10) | (1, 10) | (0, 9)) {
        return true;
    }
    // Top-right (12,0)
    if matches!((x, y), (12, 0) | (11, 0) | (12, 1)) {
        return true;
    }
    // Center (6,6)
    matches!((x, y), (6, 6) | (6, 5) | (5, 6) | (7, 6))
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

        for (y, row) in tiles.iter_mut().enumerate() {
            for (x, cell) in row.iter_mut().enumerate() {
                let is_preset = presets.iter().any(|&(px, py, _)| px == x as i32 && py == y as i32);
                *cell = if map_id.is_wall(x, y) {
                    Tile::Wall
                } else if is_safe_spawn_tile(x, y) || is_preset {
                    Tile::Floor
                } else if rng.next_f64() < map_id.block_density() {
                    Tile::Block
                } else {
                    Tile::Floor
                };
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

/// Resolution result from a lobby map vote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapVoteOutcome {
    /// No votes were cast; a random map from `MapId::ALL` was selected.
    Random(MapId),
    /// A single map led the tally.
    Winner(MapId, usize),
    /// Multiple maps tied for the lead; a winner was chosen randomly among the tied leaders.
    TieBreak(MapId, usize),
}

impl MapVoteOutcome {
    pub fn map_id(self) -> MapId {
        match self {
            Self::Random(m) | Self::Winner(m, _) | Self::TieBreak(m, _) => m,
        }
    }
}

/// Encapsulated lobby ballot box: players vote for a map (re-clicking un-votes),
/// and starting with zero votes picks randomly among all classic maps.
#[derive(Debug, Clone, Default)]
pub struct MapVoteBox {
    votes: HashMap<u32, MapId>,
}

impl MapVoteBox {
    pub fn new() -> Self {
        Self::default()
    }

    /// Casts a vote for `map`, or removes it if `seat_id` already voted for `map`.
    pub fn toggle_vote(&mut self, seat_id: u32, map: MapId) -> Option<MapId> {
        if self.votes.get(&seat_id) == Some(&map) {
            self.votes.remove(&seat_id);
            None
        } else {
            self.votes.insert(seat_id, map);
            Some(map)
        }
    }

    pub fn set_vote(&mut self, seat_id: u32, map: MapId) {
        self.votes.insert(seat_id, map);
    }

    pub fn clear_seat(&mut self, seat_id: u32) {
        self.votes.remove(&seat_id);
    }

    pub fn retain_seats(&mut self, valid_ids: &[u32]) {
        self.votes.retain(|id, _| valid_ids.contains(id));
    }

    pub fn clear_all(&mut self) {
        self.votes.clear();
    }

    pub fn total_votes(&self) -> usize {
        self.votes.len()
    }

    pub fn vote_for_seat(&self, seat_id: u32) -> Option<MapId> {
        self.votes.get(&seat_id).copied()
    }

    pub fn count_for(&self, map: MapId) -> usize {
        self.votes.values().filter(|&&m| m == map).count()
    }

    pub fn voters_for(&self, map: MapId) -> Vec<u32> {
        let mut ids: Vec<u32> = self
            .votes
            .iter()
            .filter_map(|(&id, &m)| if m == map { Some(id) } else { None })
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Returns `(highest_vote_count, leading_maps)` in canonical `MapId::ALL` order.
    pub fn leaders(&self) -> (usize, Vec<MapId>) {
        let mut best = 0usize;
        let mut leaders = Vec::new();
        for m in MapId::ALL {
            let c = self.count_for(m);
            if c > best {
                best = c;
                leaders.clear();
                leaders.push(m);
            } else if c > 0 && c == best {
                leaders.push(m);
            }
        }
        (best, leaders)
    }

    pub fn resolve(&self, rng: &mut Rng) -> MapVoteOutcome {
        let (best, leaders) = self.leaders();
        if best == 0 || leaders.is_empty() {
            let chosen = MapId::ALL[rng.gen_range(MapId::ALL.len())];
            MapVoteOutcome::Random(chosen)
        } else if leaders.len() == 1 {
            MapVoteOutcome::Winner(leaders[0], best)
        } else {
            let chosen = leaders[rng.gen_range(leaders.len())];
            MapVoteOutcome::TieBreak(chosen, best)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_votes_picks_random_across_all_maps() {
        let box_empty = MapVoteBox::new();
        let mut seen = [false; 4];
        for seed in 1..200 {
            let mut rng = Rng::from_seed(seed);
            let outcome = box_empty.resolve(&mut rng);
            let MapVoteOutcome::Random(m) = outcome else {
                panic!("expected Random when no votes cast, got {outcome:?}");
            };
            let idx = MapId::ALL.iter().position(|&x| x == m).unwrap();
            seen[idx] = true;
        }
        assert!(seen.iter().all(|&s| s), "random fallback should reach all 4 maps");
    }

    #[test]
    fn majority_vote_wins_and_toggle_clears_back_to_random() {
        let mut box_votes = MapVoteBox::new();
        assert_eq!(box_votes.toggle_vote(1, MapId::Hearts), Some(MapId::Hearts));
        assert_eq!(box_votes.count_for(MapId::Hearts), 1);

        let mut rng = Rng::from_seed(42);
        assert_eq!(
            box_votes.resolve(&mut rng),
            MapVoteOutcome::Winner(MapId::Hearts, 1)
        );

        // Clicking same map again un-votes -> back to Random
        assert_eq!(box_votes.toggle_vote(1, MapId::Hearts), None);
        assert_eq!(box_votes.total_votes(), 0);
        assert!(matches!(box_votes.resolve(&mut rng), MapVoteOutcome::Random(_)));
    }

    #[test]
    fn tied_votes_break_only_among_tied_leaders() {
        let mut box_votes = MapVoteBox::new();
        box_votes.set_vote(1, MapId::Walls);
        box_votes.set_vote(2, MapId::OnePassage);

        for seed in 1..60 {
            let mut rng = Rng::from_seed(seed);
            match box_votes.resolve(&mut rng) {
                MapVoteOutcome::TieBreak(m, 1) => {
                    assert!(matches!(m, MapId::Walls | MapId::OnePassage));
                }
                other => panic!("expected TieBreak(Walls|OnePassage, 1), got {other:?}"),
            }
        }

        // Removing seat 2 leaves Walls as sole winner
        box_votes.clear_seat(2);
        let mut rng = Rng::from_seed(7);
        assert_eq!(
            box_votes.resolve(&mut rng),
            MapVoteOutcome::Winner(MapId::Walls, 1)
        );
    }
}
