use std::collections::HashMap;

use crate::config::{PowerUpType, Tile, GRID_H, GRID_W};
use crate::rng::Rng;

/// Distinguishes original 2002 Ninja Games maps from [CUSTOM FEATURE] Modern restoration maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapEra {
    /// Original early-2000s Ninja Games Teslatron map.
    Classic,
    /// [CUSTOM FEATURE] Modern custom arena layout created for this restoration.
    Modern,
}

impl MapEra {
    pub fn label(self) -> &'static str {
        match self {
            MapEra::Classic => "Classic",
            MapEra::Modern => "Modern",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapId {
    // --- Classic 2002 Ninja Games Maps ---
    Standard,
    OnePassage,
    Walls,
    Hearts,
    // --- [CUSTOM FEATURE] Modern Restoration Maps ---
    Crossfire,
    Citadel,
    SpiralMaze,
    VoltVault,
}

impl MapId {
    pub const CLASSIC: [MapId; 4] = [
        MapId::Standard,
        MapId::OnePassage,
        MapId::Walls,
        MapId::Hearts,
    ];

    /// [CUSTOM FEATURE] 4 custom Modern arena layouts.
    pub const MODERN: [MapId; 4] = [
        MapId::Crossfire,
        MapId::Citadel,
        MapId::SpiralMaze,
        MapId::VoltVault,
    ];

    pub const ALL: [MapId; 8] = [
        MapId::Standard,
        MapId::OnePassage,
        MapId::Walls,
        MapId::Hearts,
        MapId::Crossfire,
        MapId::Citadel,
        MapId::SpiralMaze,
        MapId::VoltVault,
    ];

    pub fn era(self) -> MapEra {
        match self {
            MapId::Standard | MapId::OnePassage | MapId::Walls | MapId::Hearts => MapEra::Classic,
            // [CUSTOM FEATURE] Modern maps
            MapId::Crossfire | MapId::Citadel | MapId::SpiralMaze | MapId::VoltVault => {
                MapEra::Modern
            }
        }
    }

    pub fn is_custom(self) -> bool {
        self.era() == MapEra::Modern
    }

    pub fn slug(self) -> &'static str {
        match self {
            MapId::Standard => "standard",
            MapId::OnePassage => "one-passage",
            MapId::Walls => "walls",
            MapId::Hearts => "hearts",
            MapId::Crossfire => "crossfire",
            MapId::Citadel => "citadel",
            MapId::SpiralMaze => "spiral-maze",
            MapId::VoltVault => "volt-vault",
        }
    }

    pub fn from_slug(s: &str) -> Self {
        match s {
            "one-passage" => MapId::OnePassage,
            "walls" => MapId::Walls,
            "hearts" => MapId::Hearts,
            "crossfire" => MapId::Crossfire,
            "citadel" => MapId::Citadel,
            "spiral-maze" => MapId::SpiralMaze,
            "volt-vault" => MapId::VoltVault,
            _ => MapId::Standard,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            MapId::Standard => "Standard",
            MapId::OnePassage => "One Passage",
            MapId::Walls => "Walls",
            MapId::Hearts => "Hearts",
            MapId::Crossfire => "Crossfire",
            MapId::Citadel => "Citadel",
            MapId::SpiralMaze => "Volt Spiral",
            MapId::VoltVault => "Power Vault",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            MapId::Standard => "Classic — The original balanced 13×11 grid.",
            MapId::OnePassage => "Classic — Only one gap connects the two sides.",
            MapId::Walls => "Classic — Extra walls block the routes around the edges.",
            MapId::Hearts => "Classic — Two extra hearts sit on the center line.",
            // [CUSTOM FEATURE] Modern map descriptions
            MapId::Crossfire => "Modern [Custom] — Wide-open sniper lanes with 4 corner bunkers.",
            MapId::Citadel => "Modern [Custom] — 4-gate central fortress guarding Bomb & Lightning loot.",
            MapId::SpiralMaze => "Modern [Custom] — Twin-spiral corridors with N/S Speed Boot gates.",
            MapId::VoltVault => "Modern [Custom] — Treasure bunkers guarding 4 guaranteed power-ups.",
        }
    }

    pub fn preview_seed(self) -> u32 {
        match self {
            MapId::Standard => 101,
            MapId::OnePassage => 202,
            MapId::Walls => 303,
            MapId::Hearts => 404,
            MapId::Crossfire => 505,
            MapId::Citadel => 606,
            MapId::SpiralMaze => 707,
            MapId::VoltVault => 808,
        }
    }

    pub fn block_density(self) -> f64 {
        match self {
            MapId::Standard => 0.62,
            MapId::OnePassage => 0.60,
            MapId::Walls => 0.58,
            MapId::Hearts => 0.58,
            // [CUSTOM FEATURE] Modern map densities
            MapId::Crossfire => 0.46,
            MapId::Citadel => 0.56,
            MapId::SpiralMaze => 0.54,
            MapId::VoltVault => 0.65,
        }
    }

    /// Indestructible gray metal wall layout:
    /// - Classic maps are verified pixel-for-pixel against original Ninja Games Teslatron.
    /// - Modern maps are [CUSTOM FEATURE] balanced 13x11 layouts with guaranteed safe 5P spawns.
    pub fn is_wall(self, x: usize, y: usize) -> bool {
        match self {
            // --- Classic 2002 Maps ---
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
            // --- [CUSTOM FEATURE] Modern Maps ---
            MapId::Crossfire => {
                // Four 2x2 fortress pillars + 4 outer-cross anchor pillars; wide-open center lanes
                let in_quad = ((2..=3).contains(&x) || (9..=10).contains(&x))
                    && ((2..=3).contains(&y) || (7..=8).contains(&y));
                let anchor = matches!((x, y), (6, 1) | (6, 9) | (1, 5) | (11, 5));
                in_quad || anchor
            }
            MapId::Citadel => {
                // Central armored fortress (x=3..=9, y=3..=7) with 4 open gates at (6,3), (6,7), (3,5), (9,5)
                let ring_v = (x == 3 || x == 9) && (3..=7).contains(&y) && y != 5;
                let ring_h = (y == 3 || y == 7) && (3..=9).contains(&x) && x != 6;
                let outer_pillars = matches!(
                    (x, y),
                    (1, 1) | (11, 1) | (1, 9) | (11, 9) | (1, 3) | (11, 3) | (1, 7) | (11, 7)
                        | (3, 1) | (9, 1) | (3, 9) | (9, 9)
                );
                ring_v || ring_h || outer_pillars
            }
            MapId::SpiralMaze => {
                // Symmetric twin-spiral ribs with sneaky N/S/E/W cut-through doorways
                let horiz_ribs =
                    (y == 2 || y == 8) && ((2..=5).contains(&x) || (7..=10).contains(&x));
                let vert_ribs = (x == 2 || x == 10) && (4..=6).contains(&y);
                let inner_guard = matches!((x, y), (4, 4) | (8, 4) | (4, 6) | (8, 6));
                let corners = matches!((x, y), (1, 1) | (11, 1) | (1, 9) | (11, 9));
                horiz_ribs || vert_ribs || inner_guard || corners
            }
            MapId::VoltVault => {
                // Staggered bunker vaults protecting 4 guaranteed power-up alcoves
                matches!(
                    (x, y),
                    (2, 1)
                        | (4, 1)
                        | (8, 1)
                        | (10, 1)
                        | (2, 9)
                        | (4, 9)
                        | (8, 9)
                        | (10, 9)
                        | (1, 3)
                        | (1, 7)
                        | (11, 3)
                        | (11, 7)
                        | (4, 3)
                        | (8, 3)
                        | (4, 7)
                        | (8, 7)
                        | (2, 5)
                        | (10, 5)
                )
            }
        }
    }

    pub fn preset_powerups(self) -> Vec<(i32, i32, PowerUpType)> {
        match self {
            MapId::Hearts => vec![
                (6, 2, PowerUpType::Heart),
                (6, 8, PowerUpType::Heart),
            ],
            // [CUSTOM FEATURE] Modern map guaranteed power-up placements
            MapId::Citadel => vec![
                (4, 5, PowerUpType::Lightning),
                (8, 5, PowerUpType::Bomb),
            ],
            MapId::SpiralMaze => vec![
                (6, 2, PowerUpType::Boot),
                (6, 8, PowerUpType::Boot),
            ],
            MapId::VoltVault => vec![
                (3, 5, PowerUpType::Bomb),
                (9, 5, PowerUpType::Lightning),
                (6, 1, PowerUpType::Boot),
                (6, 9, PowerUpType::Heart),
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

    #[cfg(test)]
    pub fn resolve(&self, rng: &mut Rng) -> MapVoteOutcome {
        self.resolve_with_pool(rng, &MapId::ALL)
    }

    /// Resolves votes; when 0 votes are cast, picks randomly from `random_pool`
    /// (allows Pure 2002 mode to restrict random selection to `MapId::CLASSIC`).
    pub fn resolve_with_pool(&self, rng: &mut Rng, random_pool: &[MapId]) -> MapVoteOutcome {
        let (best, leaders) = self.leaders();
        if best == 0 || leaders.is_empty() {
            let pool = if random_pool.is_empty() {
                &MapId::ALL[..]
            } else {
                random_pool
            };
            let chosen = pool[rng.gen_range(pool.len())];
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
    use std::collections::VecDeque;

    #[test]
    fn no_votes_picks_random_across_all_maps() {
        let box_empty = MapVoteBox::new();
        let mut seen = [false; 8];
        for seed in 1..400 {
            let mut rng = Rng::from_seed(seed);
            let outcome = box_empty.resolve(&mut rng);
            let MapVoteOutcome::Random(m) = outcome else {
                panic!("expected Random when no votes cast, got {outcome:?}");
            };
            let idx = MapId::ALL.iter().position(|&x| x == m).unwrap();
            seen[idx] = true;
        }
        assert!(seen.iter().all(|&s| s), "random fallback should reach all 8 maps");

        // Classic-only pool never returns Modern maps
        for seed in 1..100 {
            let mut rng = Rng::from_seed(seed);
            let chosen = box_empty.resolve_with_pool(&mut rng, &MapId::CLASSIC).map_id();
            assert_eq!(chosen.era(), MapEra::Classic);
        }
    }

    #[test]
    fn all_eight_maps_have_clear_eras_safe_spawns_and_full_connectivity() {
        assert_eq!(MapId::CLASSIC.len(), 4);
        assert_eq!(MapId::MODERN.len(), 4);
        for m in MapId::CLASSIC {
            assert_eq!(m.era(), MapEra::Classic);
            assert!(!m.is_custom());
        }
        for m in MapId::MODERN {
            assert_eq!(m.era(), MapEra::Modern);
            assert!(m.is_custom());
        }

        for map_id in MapId::ALL {
            let mut rng = Rng::from_seed(map_id.preview_seed());
            let grid = Grid::generate(map_id, &mut rng);

            // 1. All 5 spawn points must be open Floor with >= 2 open Floor escape neighbors,
            //    and no destructible Block may spawn inside any non-wall safe spawn tile.
            for sp in crate::config::SPAWN_POINTS {
                assert_eq!(
                    grid.get(sp.x, sp.y),
                    Tile::Floor,
                    "{map_id:?}: spawn ({},{}) must be Floor",
                    sp.x,
                    sp.y
                );
                let open_adj = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .filter(|&(dx, dy)| grid.get(sp.x + dx, sp.y + dy) == Tile::Floor)
                    .count();
                assert!(
                    open_adj >= 2,
                    "{map_id:?}: spawn ({},{}) needs >=2 open escape neighbors, got {open_adj}",
                    sp.x,
                    sp.y
                );
            }
            for y in 0..GRID_H {
                for x in 0..GRID_W {
                    if is_safe_spawn_tile(x, y) && !map_id.is_wall(x, y) {
                        assert_eq!(
                            grid.get(x as i32, y as i32),
                            Tile::Floor,
                            "{map_id:?}: non-wall safe spawn tile ({x},{y}) must be Floor"
                        );
                    }
                }
            }
            for (px, py, _) in map_id.preset_powerups() {
                assert_eq!(
                    grid.get(px, py),
                    Tile::Floor,
                    "{map_id:?}: preset powerup ({px},{py}) must be on open Floor"
                );
            }

            // 2. All non-wall tiles must form a single connected arena (zero trapped pockets)
            let mut visited = [[false; GRID_W]; GRID_H];
            let mut q = VecDeque::new();
            visited[0][0] = true;
            q.push_back((0i32, 0i32));
            while let Some((cx, cy)) = q.pop_front() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if Grid::in_bounds(nx, ny)
                        && !visited[ny as usize][nx as usize]
                        && grid.get(nx, ny) != Tile::Wall
                    {
                        visited[ny as usize][nx as usize] = true;
                        q.push_back((nx, ny));
                    }
                }
            }
            for (y, row) in visited.iter().enumerate() {
                for (x, &seen) in row.iter().enumerate() {
                    if grid.get(x as i32, y as i32) != Tile::Wall {
                        assert!(
                            seen,
                            "{map_id:?}: non-wall tile ({x},{y}) is disconnected/unreachable!"
                        );
                    }
                }
            }
        }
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
