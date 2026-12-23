use std::collections::VecDeque;

use crate::config::{
    Difficulty, Direction, PowerUpType, Tile, BOMB_FUSE, CHAIN_DELAY, GRID_H, GRID_W,
};
use crate::entities::{Bomb, BotAiState, Explosion, Player, PowerUp};
use crate::maps::Grid;
use crate::rng::Rng;

#[derive(Debug, Clone)]
pub struct DangerMap {
    pub danger: [[f64; GRID_W]; GRID_H],
    pub active_fire: [[bool; GRID_W]; GRID_H],
}

#[derive(Debug, Clone, Copy)]
pub struct BotDecision {
    pub move_dir: Option<Direction>,
    pub plant_bomb: bool,
}

/// Tactical capability profile for each AI difficulty tier.
#[derive(Debug, Clone, Copy)]
struct BotProfile {
    wait_interval: f64,
    plant_chance: f64,
    powerup_max_dist: usize,
    hunt_max_dist: usize,
    use_chain_sim: bool,
    score_tiles: bool,
    hunt_traps: bool,
    chain_snipe: bool,
    prefer_high_mobility: bool,
    sd_lookahead: usize,
    enemy_weight: f64,
    multi_block_bonus: f64,
}

impl BotProfile {
    fn for_difficulty(diff: Difficulty) -> Self {
        match diff {
            Difficulty::Easy => Self {
                wait_interval: 0.42,
                plant_chance: 0.62,
                powerup_max_dist: 4,
                hunt_max_dist: 8,
                use_chain_sim: false,
                score_tiles: false,
                hunt_traps: false,
                chain_snipe: false,
                prefer_high_mobility: false,
                sd_lookahead: 0,
                enemy_weight: 0.6,
                multi_block_bonus: 0.0,
            },
            Difficulty::Normal => Self {
                wait_interval: 0.20,
                plant_chance: 0.90,
                powerup_max_dist: 9,
                hunt_max_dist: 12,
                use_chain_sim: true,
                score_tiles: true,
                hunt_traps: false,
                chain_snipe: false,
                prefer_high_mobility: false,
                sd_lookahead: 4,
                enemy_weight: 1.0,
                multi_block_bonus: 10.0,
            },
            Difficulty::Hard => Self {
                wait_interval: 0.07,
                plant_chance: 1.0,
                powerup_max_dist: 14,
                hunt_max_dist: 15,
                use_chain_sim: true,
                score_tiles: true,
                hunt_traps: true,
                chain_snipe: false,
                prefer_high_mobility: true,
                sd_lookahead: 10,
                enemy_weight: 1.45,
                multi_block_bonus: 18.0,
            },
            Difficulty::Master => Self {
                wait_interval: 0.02,
                plant_chance: 1.0,
                powerup_max_dist: 18,
                hunt_max_dist: 18,
                use_chain_sim: true,
                score_tiles: true,
                hunt_traps: true,
                chain_snipe: true,
                prefer_high_mobility: true,
                sd_lookahead: 16,
                enemy_weight: 1.9,
                multi_block_bonus: 22.0,
            },
        }
    }
}

impl DangerMap {
    pub fn build(grid: &Grid, bombs: &[Bomb], explosions: &[Explosion]) -> Self {
        let mut danger = [[f64::INFINITY; GRID_W]; GRID_H];
        let mut active_fire = [[false; GRID_W]; GRID_H];

        for ex in explosions {
            for &(tx, ty) in &ex.tiles {
                if Grid::in_bounds(tx, ty) {
                    danger[ty as usize][tx as usize] = 0.0;
                    active_fire[ty as usize][tx as usize] = true;
                }
            }
        }

        let mut fuses: Vec<f64> = bombs
            .iter()
            .map(|b| b.chain_timer.unwrap_or(b.fuse).max(0.05))
            .collect();

        // Propagate chain reactions across bombs
        for _ in 0..3 {
            for i in 0..bombs.len() {
                if bombs[i].exploded {
                    continue;
                }
                let bf = fuses[i];
                trace_rays(bombs[i].x, bombs[i].y, bombs[i].range, grid, |tx, ty| {
                    for j in 0..bombs.len() {
                        if i != j && !bombs[j].exploded && bombs[j].x == tx && bombs[j].y == ty {
                            let chain_t = bf + CHAIN_DELAY;
                            if chain_t < fuses[j] {
                                fuses[j] = chain_t;
                            }
                        }
                    }
                });
            }
        }

        for (i, b) in bombs.iter().enumerate() {
            if b.exploded {
                continue;
            }
            let bf = fuses[i];
            if Grid::in_bounds(b.x, b.y) {
                let cell = &mut danger[b.y as usize][b.x as usize];
                if bf < *cell {
                    *cell = bf;
                }
            }
            trace_rays(b.x, b.y, b.range, grid, |tx, ty| {
                let cell = &mut danger[ty as usize][tx as usize];
                if bf < *cell {
                    *cell = bf;
                }
            });
        }

        Self { danger, active_fire }
    }

    pub fn time_at(&self, x: i32, y: i32) -> f64 {
        self.danger[y as usize][x as usize]
    }

    pub fn is_fire(&self, x: i32, y: i32) -> bool {
        self.active_fire[y as usize][x as usize]
    }
}

/// Encapsulated tactical BFS planner for AI bots operating on an immutable tick snapshot.
/// Combines smooth single-tile step commitment & goal persistence with 4 distinct skill tiers
/// (Lv.1 Easy, Lv.2 Normal, Lv.3 Hard, Lv.4 Master).
pub struct BotPlanner<'a> {
    players: &'a [Player],
    grid: &'a Grid,
    bombs: &'a [Bomb],
    powerups: &'a [PowerUp],
    danger: &'a DangerMap,
    upcoming_sd: &'a [(i32, i32)],
}

impl<'a> BotPlanner<'a> {
    pub fn new(
        players: &'a [Player],
        grid: &'a Grid,
        bombs: &'a [Bomb],
        powerups: &'a [PowerUp],
        danger: &'a DangerMap,
        upcoming_sd: &'a [(i32, i32)],
    ) -> Self {
        Self {
            players,
            grid,
            bombs,
            powerups,
            danger,
            upcoming_sd,
        }
    }

    pub fn decide(&self, bot_idx: usize, dt: f64, rng: &mut Rng) -> (BotDecision, BotAiState) {
        let bot = &self.players[bot_idx];
        let profile = BotProfile::for_difficulty(bot.difficulty);
        let cx = bot.tile_x();
        let cy = bot.tile_y();
        let danger_here = self.effective_danger(cx, cy, profile);
        let in_danger = danger_here.is_finite();

        let mut next_ai = bot.ai.clone();
        next_ai.think_timer = (next_ai.think_timer - dt).max(0.0);

        // 1. Continue an already-committed single-tile step until arrival (or emergency abort)
        if let (Some((tx, ty)), Some(dir)) = (next_ai.step_target, next_ai.target_dir) {
            next_ai.step_elapsed += dt;
            let arrived = Self::has_arrived(bot, tx, ty, dir);
            let goal_still_safe = !in_danger
                || next_ai
                    .goal_tile
                    .is_none_or(|(gx, gy)| !self.effective_danger(gx, gy, profile).is_finite());

            if !arrived
                && goal_still_safe
                && self.is_step_valid(
                    bot,
                    cx,
                    cy,
                    tx,
                    ty,
                    in_danger,
                    danger_here,
                    next_ai.step_elapsed,
                    profile,
                )
            {
                let dec = self.steer_to_tile(bot, tx, ty, dir, false);
                return (dec, next_ai);
            }

            // Arrived cleanly or aborted due to obstacle/new threat
            next_ai.step_target = None;
            next_ai.target_dir = None;
            next_ai.step_elapsed = 0.0;
            if next_ai.goal_tile == Some((cx, cy)) || !goal_still_safe {
                next_ai.goal_tile = None;
            }
        }

        // 2. If idling safely in cover, respect wait_interval before re-scanning
        if !in_danger && next_ai.think_timer > 0.0 {
            return (
                BotDecision {
                    move_dir: None,
                    plant_bomb: false,
                },
                next_ai,
            );
        }

        // 3. Compute the next committed tile step & multi-tile goal
        let (plan_dir, plan_goal, want_bomb) =
            self.compute_plan(bot, cx, cy, &next_ai, profile, rng);

        if let Some(d) = plan_dir {
            let (dx, dy) = d.delta();
            let tx = cx + dx;
            let ty = cy + dy;
            next_ai.target_dir = Some(d);
            next_ai.step_target = Some((tx, ty));
            next_ai.goal_tile = plan_goal;
            next_ai.last_dir = Some(d);
            next_ai.step_elapsed = 0.0;
            next_ai.think_timer = 0.0;
            let dec = self.steer_to_tile(bot, tx, ty, d, want_bomb);
            (dec, next_ai)
        } else {
            next_ai.target_dir = None;
            next_ai.step_target = None;
            next_ai.goal_tile = None;
            next_ai.step_elapsed = 0.0;
            next_ai.think_timer = profile.wait_interval;
            (
                BotDecision {
                    move_dir: None,
                    plant_bomb: want_bomb,
                },
                next_ai,
            )
        }
    }

    fn effective_danger(&self, x: i32, y: i32, profile: BotProfile) -> f64 {
        let mut t = self.danger.time_at(x, y);
        if profile.sd_lookahead > 0 && !self.upcoming_sd.is_empty() {
            let limit = profile.sd_lookahead.min(self.upcoming_sd.len());
            for (idx, &(sx, sy)) in self.upcoming_sd[..limit].iter().enumerate() {
                if sx == x && sy == y {
                    let sd_eta = 0.72 * ((idx + 1) as f64);
                    if sd_eta < t {
                        t = sd_eta;
                    }
                    break;
                }
            }
        }
        t
    }

    fn has_arrived(bot: &Player, tx: i32, ty: i32, dir: Direction) -> bool {
        let fx = tx as f64;
        let fy = ty as f64;
        let perp_ok = if dir.is_vertical() {
            (bot.x - fx).abs() <= 0.18
        } else {
            (bot.y - fy).abs() <= 0.18
        };
        if !perp_ok {
            return false;
        }
        match dir {
            Direction::Right => bot.x >= fx - 0.06,
            Direction::Left => bot.x <= fx + 0.06,
            Direction::Down => bot.y >= fy - 0.06,
            Direction::Up => bot.y <= fy + 0.06,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn is_step_valid(
        &self,
        bot: &Player,
        cx: i32,
        cy: i32,
        tx: i32,
        ty: i32,
        in_danger: bool,
        danger_here: f64,
        step_elapsed: f64,
        profile: BotProfile,
    ) -> bool {
        if step_elapsed > 0.65 || (tx - cx).abs() + (ty - cy).abs() > 1 {
            return false;
        }
        if tx == cx && ty == cy {
            return true;
        }
        if !self.can_step(tx, ty, bot.id) {
            return false;
        }
        let target_danger = self.effective_danger(tx, ty, profile);
        if !in_danger {
            !target_danger.is_finite()
        } else if !target_danger.is_finite() {
            true
        } else {
            target_danger >= 0.25 && (danger_here >= 0.25 || target_danger > danger_here)
        }
    }

    fn can_step(&self, tx: i32, ty: i32, bot_id: u32) -> bool {
        if !Grid::in_bounds(tx, ty) || self.grid.is_solid(tx, ty) {
            return false;
        }
        if let Some(b) = self.bombs.iter().find(|b| !b.exploded && b.x == tx && b.y == ty) {
            if !b.can_pass(bot_id) {
                return false;
            }
        }
        !self.danger.is_fire(tx, ty)
    }

    fn steer_to_tile(
        &self,
        bot: &Player,
        tx: i32,
        ty: i32,
        dir: Direction,
        plant_bomb: bool,
    ) -> BotDecision {
        let cx = bot.tile_x();
        let cy = bot.tile_y();

        if Grid::in_bounds(tx, ty) && self.danger.is_fire(tx, ty) && !self.danger.is_fire(cx, cy) {
            return BotDecision {
                move_dir: None,
                plant_bomb: false,
            };
        }

        if !dir.is_vertical() && (bot.y - ty as f64).abs() > 0.22 {
            let align = if ty as f64 > bot.y {
                Direction::Down
            } else {
                Direction::Up
            };
            return BotDecision {
                move_dir: Some(align),
                plant_bomb,
            };
        }
        if dir.is_vertical() && (bot.x - tx as f64).abs() > 0.22 {
            let align = if tx as f64 > bot.x {
                Direction::Right
            } else {
                Direction::Left
            };
            return BotDecision {
                move_dir: Some(align),
                plant_bomb,
            };
        }

        BotDecision {
            move_dir: Some(dir),
            plant_bomb,
        }
    }

    /// Deterministic direction priority: straight first, perpendiculars next, 180-degree reversal last.
    fn ordered_dirs(last_dir: Option<Direction>, bot_id: u32) -> [Direction; 4] {
        if let Some(d) = last_dir {
            let (p1, p2) = if d.is_vertical() {
                if bot_id.is_multiple_of(2) {
                    (Direction::Left, Direction::Right)
                } else {
                    (Direction::Right, Direction::Left)
                }
            } else if bot_id.is_multiple_of(2) {
                (Direction::Up, Direction::Down)
            } else {
                (Direction::Down, Direction::Up)
            };
            [d, p1, p2, d.opposite()]
        } else {
            let shift = (bot_id as usize) % 4;
            [
                Direction::ALL[shift],
                Direction::ALL[(shift + 1) % 4],
                Direction::ALL[(shift + 2) % 4],
                Direction::ALL[(shift + 3) % 4],
            ]
        }
    }

    fn compute_plan(
        &self,
        bot: &Player,
        sx: i32,
        sy: i32,
        ai: &BotAiState,
        profile: BotProfile,
        rng: &mut Rng,
    ) -> (Option<Direction>, Option<(i32, i32)>, bool) {
        let danger_here = self.effective_danger(sx, sy, profile);

        // 1. Escape active or impending blast / Sudden Death danger
        if danger_here.is_finite() {
            if let Some((gx, gy)) = ai.goal_tile {
                if (gx, gy) != (sx, sy) && !self.effective_danger(gx, gy, profile).is_finite() {
                    if let Some((dir, goal)) =
                        self.bfs_to_goal(bot, (sx, sy), true, ai.last_dir, profile, |x, y, _| {
                            x == gx && y == gy
                        })
                    {
                        return (Some(dir), Some(goal), false);
                    }
                }
            }
            if let Some((esc_dir, esc_goal)) =
                self.find_best_escape(bot, sx, sy, danger_here, ai.last_dir, profile)
            {
                return (Some(esc_dir), Some(esc_goal), false);
            }
            let mut best_dir = None;
            let mut best_time = danger_here + 0.05;
            for d in Self::ordered_dirs(ai.last_dir, bot.id) {
                let (dx, dy) = d.delta();
                let nx = sx + dx;
                let ny = sy + dy;
                if self.can_step(nx, ny, bot.id)
                    && self.effective_danger(nx, ny, profile) > best_time
                {
                    best_time = self.effective_danger(nx, ny, profile);
                    best_dir = Some(d);
                }
            }
            let goal = best_dir.map(|d| {
                let (dx, dy) = d.delta();
                (sx + dx, sy + dy)
            });
            return (best_dir, goal, false);
        }

        // 2. Plant bomb if standing on a valuable spot with a verified safe escape
        let bomb_here = self.bombs.iter().any(|b| !b.exploded && b.x == sx && b.y == sy);
        if bot.active_bombs < bot.max_bombs && !bomb_here {
            let spot_score = self.evaluate_bomb_spot(bot, sx, sy, profile);
            // If we have an urgent kill/trap/chain-snipe, OR a normal valuable target, plant!
            let urgent_kill = spot_score >= 95.0;
            if spot_score > 0.0 {
                if let Some((esc_dir, esc_goal)) =
                    self.find_safe_escape_if_bomb(bot, sx, sy, ai.last_dir, profile)
                {
                    if !urgent_kill && profile.plant_chance < 1.0 && rng.next_f64() > profile.plant_chance {
                        // Brief human-like hesitation on Easy/Normal without pacing away
                        return (None, None, false);
                    }
                    // On Hard/Master, if a much better multi-block/kill spot is 1 step away and this
                    // tile only hits 1 crate (no enemy), prefer stepping to the better spot unless
                    // we explicitly walked to this tile as our goal.
                    let skip_for_better = profile.score_tiles
                        && !urgent_kill
                        && spot_score < 32.0
                        && ai.goal_tile.is_some_and(|g| g != (sx, sy));
                    if !skip_for_better {
                        return (Some(esc_dir), Some(esc_goal), true);
                    }
                }
            }
        }

        // 3. Collect nearby safe power-ups (scored by value on Hard/Master)
        if !self.powerups.is_empty() {
            if let Some((gx, gy)) = ai.goal_tile {
                if (gx, gy) != (sx, sy)
                    && !self.effective_danger(gx, gy, profile).is_finite()
                    && self.has_collectible_powerup(gx, gy)
                {
                    if let Some((pu_dir, pu_goal)) =
                        self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, profile, |x, y, dist| {
                            dist <= profile.powerup_max_dist && x == gx && y == gy
                        })
                    {
                        return (Some(pu_dir), Some(pu_goal), false);
                    }
                }
            }
            if let Some((pu_dir, pu_goal)) =
                self.find_best_powerup(bot, sx, sy, ai.last_dir, profile)
            {
                return (Some(pu_dir), Some(pu_goal), false);
            }
        }

        // If all bombs are currently deployed and no safe power-ups are available,
        // wait calmly in cover (Master bots step out of dead-end 1-exit corners if safe).
        if bot.active_bombs >= bot.max_bombs {
            if profile.prefer_high_mobility && self.safe_exit_count(bot, sx, sy, profile) <= 1 {
                if let Some((dir, goal)) =
                    self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, profile, |x, y, dist| {
                        dist > 0
                            && dist <= 3
                            && !self.effective_danger(x, y, profile).is_finite()
                            && self.safe_exit_count(bot, x, y, profile) >= 2
                    })
                {
                    return (Some(dir), Some(goal), false);
                }
            }
            return (None, None, false);
        }

        // 4. Hunt high-value bombing spots (enemies, kill-traps, chain-snipes, multi-block clusters)
        if let Some((gx, gy)) = ai.goal_tile {
            if (gx, gy) != (sx, sy)
                && !self.effective_danger(gx, gy, profile).is_finite()
                && self.evaluate_bomb_spot(bot, gx, gy, profile) > 0.0
                && self
                    .find_safe_escape_if_bomb(bot, gx, gy, ai.last_dir, profile)
                    .is_some()
            {
                if let Some((hunt_dir, hunt_goal)) =
                    self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, profile, |x, y, _| {
                        x == gx && y == gy
                    })
                {
                    return (Some(hunt_dir), Some(hunt_goal), false);
                }
            }
        }
        if let Some((hunt_dir, hunt_goal)) =
            self.find_best_bomb_spot(bot, sx, sy, ai.last_dir, profile)
        {
            return (Some(hunt_dir), Some(hunt_goal), false);
        }

        // 5. Advance smoothly via BFS toward the nearest alive opponent (uses perceived/remote position)
        if let Some(opp) = self
            .players
            .iter()
            .filter(|p| p.alive && p.id != bot.id)
            .min_by(|a, b| {
                let (ax, ay) = a.perceived_pos();
                let (bx, by) = b.perceived_pos();
                let da = (ax - bot.x).hypot(ay - bot.y);
                let db = (bx - bot.x).hypot(by - bot.y);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            let ox = opp.perceived_tile_x();
            let oy = opp.perceived_tile_y();
            let cur_dist = (sx - ox).abs() + (sy - oy).abs();
            if cur_dist > 1 {
                if let Some((gx, gy)) = ai.goal_tile {
                    if (gx, gy) != (sx, sy)
                        && !self.effective_danger(gx, gy, profile).is_finite()
                        && (gx - ox).abs() + (gy - oy).abs() < cur_dist
                    {
                        if let Some((dir, goal)) =
                            self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, profile, |x, y, _| {
                                x == gx && y == gy
                            })
                        {
                            return (Some(dir), Some(goal), false);
                        }
                    }
                }
                if let Some((dir, goal)) =
                    self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, profile, |x, y, dist| {
                        dist > 0
                            && !self.effective_danger(x, y, profile).is_finite()
                            && (x - ox).abs() + (y - oy).abs() < cur_dist
                    })
                {
                    return (Some(dir), Some(goal), false);
                }
            }
        }

        (None, None, false)
    }

    fn safe_exit_count(&self, bot: &Player, x: i32, y: i32, profile: BotProfile) -> usize {
        let mut count = 0;
        for d in Direction::ALL {
            let (dx, dy) = d.delta();
            let nx = x + dx;
            let ny = y + dy;
            if self.can_step(nx, ny, bot.id) && !self.effective_danger(nx, ny, profile).is_finite() {
                count += 1;
            }
        }
        count
    }

    fn safe_exit_count_with_grid(
        &self,
        bot_id: u32,
        x: i32,
        y: i32,
        hyp_danger: &[[f64; GRID_W]; GRID_H],
        profile: BotProfile,
    ) -> usize {
        let mut count = 0;
        for d in Direction::ALL {
            let (dx, dy) = d.delta();
            let nx = x + dx;
            let ny = y + dy;
            if self.can_step(nx, ny, bot_id)
                && !hyp_danger[ny as usize][nx as usize].is_finite()
                && !self.effective_danger(nx, ny, profile).is_finite()
            {
                count += 1;
            }
        }
        count
    }

    fn has_collectible_powerup(&self, x: i32, y: i32) -> bool {
        self.powerups.iter().any(|p| p.x == x && p.y == y)
    }

    fn powerup_value(&self, bot: &Player, kind: PowerUpType) -> f64 {
        match kind {
            PowerUpType::Heart => {
                if bot.lives < 3 {
                    68.0
                } else {
                    28.0
                }
            }
            PowerUpType::Bomb => {
                if bot.max_bombs < 3 {
                    44.0
                } else {
                    24.0
                }
            }
            PowerUpType::Boot => {
                if bot.speed_level < 4 {
                    38.0
                } else {
                    18.0
                }
            }
            PowerUpType::Lightning => {
                if bot.bomb_range < 4 {
                    36.0
                } else {
                    20.0
                }
            }
        }
    }

    fn find_best_powerup(
        &self,
        bot: &Player,
        sx: i32,
        sy: i32,
        last_dir: Option<Direction>,
        profile: BotProfile,
    ) -> Option<(Direction, (i32, i32))> {
        if !profile.score_tiles {
            return self.bfs_to_goal(bot, (sx, sy), false, last_dir, profile, |x, y, dist| {
                dist > 0
                    && dist <= profile.powerup_max_dist
                    && !self.effective_danger(x, y, profile).is_finite()
                    && self.has_collectible_powerup(x, y)
            });
        }

        let mut visited = [[false; GRID_W]; GRID_H];
        visited[sy as usize][sx as usize] = true;
        let mut queue: VecDeque<(i32, i32, Option<Direction>, usize)> = VecDeque::new();
        queue.push_back((sx, sy, None, 0));
        let dirs = Self::ordered_dirs(last_dir, bot.id);

        let mut best: Option<(f64, Direction, (i32, i32))> = None;

        while let Some((cx, cy, first_dir, dist)) = queue.pop_front() {
            if dist > 0 {
                if let Some(pu) = self.powerups.iter().find(|p| p.x == cx && p.y == cy) {
                    let mut score = self.powerup_value(bot, pu.kind) - (dist as f64) * 5.0;
                    // Bonus for denying a power-up an opponent is close to
                    if profile.hunt_traps {
                        let opp_near = self.players.iter().any(|p| {
                            p.alive
                                && p.id != bot.id
                                && (p.perceived_tile_x() - cx).abs()
                                    + (p.perceived_tile_y() - cy).abs()
                                    <= 4
                        });
                        if opp_near {
                            score += 12.0;
                        }
                    }
                    if let Some(d) = first_dir {
                        if best.is_none_or(|(bs, _, _)| score > bs) {
                            best = Some((score, d, (cx, cy)));
                        }
                    }
                }
            }
            if dist >= profile.powerup_max_dist {
                continue;
            }
            for d in dirs {
                let (dx, dy) = d.delta();
                let nx = cx + dx;
                let ny = cy + dy;
                if !self.can_step(nx, ny, bot.id) || visited[ny as usize][nx as usize] {
                    continue;
                }
                if self.effective_danger(nx, ny, profile).is_finite() {
                    continue;
                }
                visited[ny as usize][nx as usize] = true;
                queue.push_back((nx, ny, first_dir.or(Some(d)), dist + 1));
            }
        }

        best.map(|(_, d, g)| (d, g))
    }

    fn find_best_bomb_spot(
        &self,
        bot: &Player,
        sx: i32,
        sy: i32,
        last_dir: Option<Direction>,
        profile: BotProfile,
    ) -> Option<(Direction, (i32, i32))> {
        if !profile.score_tiles {
            return self.bfs_to_goal(bot, (sx, sy), false, last_dir, profile, |x, y, dist| {
                dist > 0
                    && dist <= profile.hunt_max_dist
                    && !self.effective_danger(x, y, profile).is_finite()
                    && self.evaluate_bomb_spot(bot, x, y, profile) > 0.0
                    && self
                        .find_safe_escape_if_bomb(bot, x, y, last_dir, profile)
                        .is_some()
            });
        }

        let mut visited = [[false; GRID_W]; GRID_H];
        visited[sy as usize][sx as usize] = true;
        let mut queue: VecDeque<(i32, i32, Option<Direction>, usize)> = VecDeque::new();
        queue.push_back((sx, sy, None, 0));
        let dirs = Self::ordered_dirs(last_dir, bot.id);

        let mut best: Option<(f64, Direction, (i32, i32))> = None;

        while let Some((cx, cy, first_dir, dist)) = queue.pop_front() {
            if dist > 0 {
                let raw = self.evaluate_bomb_spot(bot, cx, cy, profile);
                if raw > 0.0 {
                    let net = raw - (dist as f64) * 6.5;
                    let beats_best = best.is_none_or(|(bs, _, _)| net > bs);
                    if beats_best
                        && self
                            .find_safe_escape_if_bomb(bot, cx, cy, last_dir, profile)
                            .is_some()
                    {
                        if let Some(d) = first_dir {
                            best = Some((net, d, (cx, cy)));
                        }
                    }
                }
            }
            if dist >= profile.hunt_max_dist {
                continue;
            }
            for d in dirs {
                let (dx, dy) = d.delta();
                let nx = cx + dx;
                let ny = cy + dy;
                if !self.can_step(nx, ny, bot.id) || visited[ny as usize][nx as usize] {
                    continue;
                }
                if self.effective_danger(nx, ny, profile).is_finite() {
                    continue;
                }
                visited[ny as usize][nx as usize] = true;
                queue.push_back((nx, ny, first_dir.or(Some(d)), dist + 1));
            }
        }

        best.map(|(_, d, g)| (d, g))
    }

    /// Evaluates how valuable placing a bomb at `(x, y)` is for `bot` under `profile`.
    /// Returns `0.0` if placing a bomb here hits nothing useful.
    fn evaluate_bomb_spot(&self, bot: &Player, x: i32, y: i32, profile: BotProfile) -> f64 {
        let range = bot.bomb_range as i32;
        let mut blocks_hit = 0u32;
        let mut chains_existing_bomb = false;

        let check_block_r = if profile.score_tiles {
            range
        } else {
            range.min(2)
        };
        for d in Direction::ALL {
            let (dx, dy) = d.delta();
            for i in 1..=check_block_r {
                let nx = x + dx * i;
                let ny = y + dy * i;
                if !Grid::in_bounds(nx, ny) {
                    break;
                }
                if self.bombs.iter().any(|b| !b.exploded && b.x == nx && b.y == ny) {
                    chains_existing_bomb = true;
                }
                match self.grid.get(nx, ny) {
                    Tile::Wall => break,
                    Tile::Block => {
                        blocks_hit += 1;
                        break;
                    }
                    Tile::Floor => {}
                }
            }
        }

        let mut enemies_direct = 0u32;
        let mut enemy_close_pressure = 0u32;
        for p in self.players {
            if !p.alive || p.id == bot.id {
                continue;
            }
            let px = p.perceived_tile_x();
            let py = p.perceived_tile_y();
            let manhattan = (px - x).abs() + (py - y).abs();
            if (px == x && (py - y).abs() <= range && self.clear_line(x, y, px, py))
                || (py == y && (px - x).abs() <= range && self.clear_line(x, y, px, py))
            {
                enemies_direct += 1;
            } else if profile.enemy_weight >= 1.0 && manhattan <= 2 {
                enemy_close_pressure += 1;
            }
        }

        // Fast exit: nothing in range and no opponent nearby to trap
        if blocks_hit == 0 && enemies_direct == 0 && enemy_close_pressure == 0 {
            if !profile.hunt_traps {
                return 0.0;
            }
            let any_opp_within_3 = self.players.iter().any(|p| {
                p.alive
                    && p.id != bot.id
                    && (p.perceived_tile_x() - x).abs() + (p.perceived_tile_y() - y).abs() <= 3
            });
            if !any_opp_within_3 {
                return 0.0;
            }
        }

        let mut score = 0.0;
        if blocks_hit > 0 {
            score += (blocks_hit as f64) * 18.0;
            if blocks_hit >= 2 {
                score += ((blocks_hit - 1) as f64) * profile.multi_block_bonus;
            }
        }
        if enemies_direct > 0 {
            score += (enemies_direct as f64) * 52.0 * profile.enemy_weight;
        }
        if enemy_close_pressure > 0 {
            score += (enemy_close_pressure as f64) * 20.0 * profile.enemy_weight;
        }

        // Advanced Hard/Master tactical analysis: chain-snipes and opponent cage/trap evaluation
        if profile.hunt_traps || profile.chain_snipe {
            let (hyp_danger, eff_fuse) = self.simulate_bomb_danger(x, y, bot.bomb_range);

            // Chain-detonation ambush snipe (Master): bomb chains off a short-fuse bomb to hit an enemy!
            if profile.chain_snipe && (chains_existing_bomb || eff_fuse < 1.35) {
                for p in self.players {
                    if !p.alive || p.id == bot.id {
                        continue;
                    }
                    let px = p.perceived_tile_x();
                    let py = p.perceived_tile_y();
                    if Grid::in_bounds(px, py)
                        && hyp_danger[py as usize][px as usize] < 1.25
                        && !self.danger.time_at(px, py).is_finite()
                    {
                        score += 85.0;
                    }
                }
            }

            // Trap / cage detection: simulate opponent escape count before vs after this bomb
            if profile.hunt_traps {
                let trap_radius = if profile.chain_snipe { 3 } else { 2 };
                for p in self.players {
                    if !p.alive || p.id == bot.id {
                        continue;
                    }
                    let px = p.perceived_tile_x();
                    let py = p.perceived_tile_y();
                    if (px - x).abs() + (py - y).abs() > trap_radius {
                        continue;
                    }
                    let escapes_before =
                        self.count_safe_escapes(p.id, px, py, p.speed(), &self.danger.danger);
                    let escapes_after =
                        self.count_safe_escapes(p.id, px, py, p.speed(), &hyp_danger);
                    if escapes_after == 0 {
                        // Guaranteed cage / kill trap!
                        score += 185.0;
                    } else if escapes_after == 1 && escapes_before > 1 {
                        // Corner squeeze leaving only 1 escape tile!
                        score += 68.0;
                    } else if escapes_after < escapes_before {
                        // Cuts off escape options
                        score += 22.0;
                    }
                }
            }
        }

        score
    }

    /// Simulates the full danger map (including chain reactions) if a bomb were placed at `(bx, by)`.
    fn simulate_bomb_danger(
        &self,
        bx: i32,
        by: i32,
        range: u8,
    ) -> ([[f64; GRID_W]; GRID_H], f64) {
        let mut danger = self.danger.danger;
        let existing_here = danger[by as usize][bx as usize];
        let mut new_fuse = if existing_here.is_finite() {
            (existing_here + CHAIN_DELAY).min(BOMB_FUSE)
        } else {
            BOMB_FUSE
        };

        // Check if our new bomb's rays hit any existing bomb with a shorter fuse
        let mut bomb_fuses: Vec<f64> = self
            .bombs
            .iter()
            .map(|b| b.chain_timer.unwrap_or(b.fuse).max(0.05))
            .collect();

        trace_rays(bx, by, range, self.grid, |tx, ty| {
            for (i, b) in self.bombs.iter().enumerate() {
                if !b.exploded && b.x == tx && b.y == ty {
                    let chain_t = bomb_fuses[i] + CHAIN_DELAY;
                    if chain_t < new_fuse {
                        // Existing bomb will detonate into our new bomb if our rays reach each other
                        let b_hits_new = (b.x == bx && (b.y - by).abs() <= b.range as i32 && self.clear_line(b.x, b.y, bx, by))
                            || (b.y == by && (b.x - bx).abs() <= b.range as i32 && self.clear_line(b.x, b.y, bx, by));
                        if b_hits_new {
                            new_fuse = chain_t;
                        }
                    }
                }
            }
        });

        // Mark new bomb + rays on danger grid, and propagate chain to any bomb it hits
        if new_fuse < danger[by as usize][bx as usize] {
            danger[by as usize][bx as usize] = new_fuse;
        }
        trace_rays(bx, by, range, self.grid, |tx, ty| {
            if new_fuse < danger[ty as usize][tx as usize] {
                danger[ty as usize][tx as usize] = new_fuse;
            }
            for (i, b) in self.bombs.iter().enumerate() {
                if !b.exploded && b.x == tx && b.y == ty {
                    let chain_t = new_fuse + CHAIN_DELAY;
                    if chain_t < bomb_fuses[i] {
                        bomb_fuses[i] = chain_t;
                    }
                }
            }
        });

        // One more pass to apply accelerated existing bombs onto the hypothetical danger grid
        for (i, b) in self.bombs.iter().enumerate() {
            if b.exploded {
                continue;
            }
            let bf = bomb_fuses[i];
            if bf < danger[b.y as usize][b.x as usize] {
                danger[b.y as usize][b.x as usize] = bf;
            }
            trace_rays(b.x, b.y, b.range, self.grid, |tx, ty| {
                if bf < danger[ty as usize][tx as usize] {
                    danger[ty as usize][tx as usize] = bf;
                }
            });
        }

        (danger, new_fuse)
    }

    /// Counts how many distinct safe tiles (up to 4) a player at `(sx, sy)` can reach under `danger_grid`.
    fn count_safe_escapes(
        &self,
        player_id: u32,
        sx: i32,
        sy: i32,
        speed: f64,
        danger_grid: &[[f64; GRID_W]; GRID_H],
    ) -> usize {
        if !Grid::in_bounds(sx, sy) {
            return 0;
        }
        let max_steps = ((speed * 1.8) as usize).clamp(2, 5);
        let mut visited = [[false; GRID_W]; GRID_H];
        visited[sy as usize][sx as usize] = true;
        let mut queue: VecDeque<(i32, i32, usize)> = VecDeque::new();
        queue.push_back((sx, sy, 0));
        let mut safe_count = 0usize;

        while let Some((cx, cy, dist)) = queue.pop_front() {
            if !danger_grid[cy as usize][cx as usize].is_finite() {
                safe_count += 1;
                if safe_count >= 4 {
                    return safe_count;
                }
            }
            if dist >= max_steps {
                continue;
            }
            for d in Direction::ALL {
                let (dx, dy) = d.delta();
                let nx = cx + dx;
                let ny = cy + dy;
                if !self.can_step(nx, ny, player_id) || visited[ny as usize][nx as usize] {
                    continue;
                }
                let dt_here = danger_grid[ny as usize][nx as usize];
                if dt_here < ((dist + 1) as f64) / speed + 0.25 {
                    continue;
                }
                visited[ny as usize][nx as usize] = true;
                queue.push_back((nx, ny, dist + 1));
            }
        }
        safe_count
    }

    fn clear_line(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        let dx = (x1 - x0).signum();
        let dy = (y1 - y0).signum();
        let mut cx = x0 + dx;
        let mut cy = y0 + dy;
        while cx != x1 || cy != y1 {
            if self.grid.is_solid(cx, cy) {
                return false;
            }
            cx += dx;
            cy += dy;
        }
        true
    }

    fn find_best_escape(
        &self,
        bot: &Player,
        sx: i32,
        sy: i32,
        danger_here: f64,
        last_dir: Option<Direction>,
        profile: BotProfile,
    ) -> Option<(Direction, (i32, i32))> {
        if !profile.prefer_high_mobility {
            return self.bfs_to_goal(bot, (sx, sy), true, last_dir, profile, |x, y, dist| {
                let t = self.effective_danger(x, y, profile);
                !t.is_finite() || (dist > 0 && t > danger_here + 0.45)
            });
        }

        let mut visited = [[false; GRID_W]; GRID_H];
        visited[sy as usize][sx as usize] = true;
        let mut queue: VecDeque<(i32, i32, Option<Direction>, usize)> = VecDeque::new();
        queue.push_back((sx, sy, None, 0));
        let speed = bot.speed();
        let dirs = Self::ordered_dirs(last_dir, bot.id);

        let mut best: Option<(f64, Direction, (i32, i32))> = None;

        while let Some((cx, cy, first_dir, dist)) = queue.pop_front() {
            if dist > 0 {
                let t = self.effective_danger(cx, cy, profile);
                let is_safe = !t.is_finite();
                let is_better_delay = t > danger_here + 0.45;
                if is_safe || is_better_delay {
                    if let Some(d) = first_dir {
                        let exits = self.safe_exit_count(bot, cx, cy, profile) as f64;
                        let center_dist = ((cx - 6).abs() + (cy - 5).abs()) as f64;
                        let mut score = if is_safe { 100.0 } else { 20.0 + t * 10.0 };
                        score += exits * 11.0 - (dist as f64) * 7.5 - center_dist * 0.9;
                        if best.is_none_or(|(bs, _, _)| score > bs) {
                            best = Some((score, d, (cx, cy)));
                        }
                    }
                }
            }
            if dist >= 7 {
                continue;
            }
            for d in dirs {
                let (dx, dy) = d.delta();
                let nx = cx + dx;
                let ny = cy + dy;
                if !self.can_step(nx, ny, bot.id) || visited[ny as usize][nx as usize] {
                    continue;
                }
                let d_time = self.effective_danger(nx, ny, profile);
                if d_time < ((dist + 1) as f64) / speed + 0.15 {
                    continue;
                }
                visited[ny as usize][nx as usize] = true;
                queue.push_back((nx, ny, first_dir.or(Some(d)), dist + 1));
            }
        }

        best.map(|(_, d, g)| (d, g))
    }

    fn find_safe_escape_if_bomb(
        &self,
        bot: &Player,
        bx: i32,
        by: i32,
        last_dir: Option<Direction>,
        profile: BotProfile,
    ) -> Option<(Direction, (i32, i32))> {
        let (hyp_danger, eff_fuse) = if profile.use_chain_sim {
            self.simulate_bomb_danger(bx, by, bot.bomb_range)
        } else {
            let mut d = self.danger.danger;
            d[by as usize][bx as usize] = d[by as usize][bx as usize].min(BOMB_FUSE);
            trace_rays(bx, by, bot.bomb_range, self.grid, |tx, ty| {
                d[ty as usize][tx as usize] = d[ty as usize][tx as usize].min(BOMB_FUSE);
            });
            (d, BOMB_FUSE)
        };

        let speed = bot.speed();
        let max_steps = ((speed * (eff_fuse - 0.35).max(0.5)) as usize).clamp(2, 7);
        let mut visited = [[false; GRID_W]; GRID_H];
        visited[by as usize][bx as usize] = true;

        let mut queue: VecDeque<(i32, i32, Direction, usize)> = VecDeque::new();
        let dirs = Self::ordered_dirs(last_dir, bot.id);

        for d in dirs {
            let (dx, dy) = d.delta();
            let nx = bx + dx;
            let ny = by + dy;
            if !self.can_step(nx, ny, bot.id) {
                continue;
            }
            let step_danger = hyp_danger[ny as usize][nx as usize]
                .min(self.effective_danger(nx, ny, profile));
            if step_danger < 1.0 / speed + 0.28 {
                continue;
            }
            visited[ny as usize][nx as usize] = true;
            queue.push_back((nx, ny, d, 1));
        }

        let mut best: Option<(f64, Direction, (i32, i32))> = None;

        while let Some((cx, cy, first_dir, dist)) = queue.pop_front() {
            let completely_safe = !hyp_danger[cy as usize][cx as usize].is_finite()
                && !self.effective_danger(cx, cy, profile).is_finite();
            if completely_safe {
                if !profile.prefer_high_mobility {
                    return Some((first_dir, (cx, cy)));
                }
                let exits = self.safe_exit_count_with_grid(bot.id, cx, cy, &hyp_danger, profile) as f64;
                let center_dist = ((cx - 6).abs() + (cy - 5).abs()) as f64;
                let score = exits * 12.0 - (dist as f64) * 4.5 - center_dist * 0.8;
                if best.is_none_or(|(bs, _, _)| score > bs) {
                    best = Some((score, first_dir, (cx, cy)));
                }
            }
            if dist >= max_steps {
                continue;
            }
            for d in dirs {
                let (dx, dy) = d.delta();
                let nx = cx + dx;
                let ny = cy + dy;
                if !self.can_step(nx, ny, bot.id) || visited[ny as usize][nx as usize] {
                    continue;
                }
                let step_danger = hyp_danger[ny as usize][nx as usize]
                    .min(self.effective_danger(nx, ny, profile));
                if step_danger < ((dist + 1) as f64) / speed + 0.30 {
                    continue;
                }
                visited[ny as usize][nx as usize] = true;
                queue.push_back((nx, ny, first_dir, dist + 1));
            }
        }

        best.map(|(_, d, g)| (d, g))
    }

    fn bfs_to_goal<F>(
        &self,
        bot: &Player,
        start: (i32, i32),
        allow_danger: bool,
        last_dir: Option<Direction>,
        profile: BotProfile,
        goal: F,
    ) -> Option<(Direction, (i32, i32))>
    where
        F: Fn(i32, i32, usize) -> bool,
    {
        let (sx, sy) = start;
        let mut visited = [[false; GRID_W]; GRID_H];
        visited[sy as usize][sx as usize] = true;
        let mut queue: VecDeque<(i32, i32, Option<Direction>, usize)> = VecDeque::new();
        queue.push_back((sx, sy, None, 0));
        let speed = bot.speed();
        let dirs = Self::ordered_dirs(last_dir, bot.id);

        while let Some((cx, cy, first_dir, dist)) = queue.pop_front() {
            if dist > 0 && goal(cx, cy, dist) {
                return first_dir.map(|d| (d, (cx, cy)));
            }
            if dist >= 18 {
                continue;
            }
            for d in dirs {
                let (dx, dy) = d.delta();
                let nx = cx + dx;
                let ny = cy + dy;
                if !self.can_step(nx, ny, bot.id) || visited[ny as usize][nx as usize] {
                    continue;
                }
                let d_time = self.effective_danger(nx, ny, profile);
                if !allow_danger && d_time.is_finite() {
                    continue;
                }
                if allow_danger && d_time < ((dist + 1) as f64) / speed + 0.15 {
                    continue;
                }
                visited[ny as usize][nx as usize] = true;
                queue.push_back((nx, ny, first_dir.or(Some(d)), dist + 1));
            }
        }
        None
    }
}

fn trace_rays<F: FnMut(i32, i32)>(bx: i32, by: i32, range: u8, grid: &Grid, mut visit: F) {
    for dir in Direction::ALL {
        let (dx, dy) = dir.delta();
        for i in 1..=(range as i32) {
            let nx = bx + dx * i;
            let ny = by + dy * i;
            if !Grid::in_bounds(nx, ny) {
                break;
            }
            let t = grid.get(nx, ny);
            if t == Tile::Wall {
                break;
            }
            visit(nx, ny);
            if t == Tile::Block {
                break;
            }
        }
    }
}
