use std::collections::VecDeque;

use crate::config::{Difficulty, Direction, PowerUpType, Tile, CHAIN_DELAY, GRID_H, GRID_W};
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
/// Uses single-tile step commitment and multi-tile goal persistence so bots glide cleanly
/// down corridors and wait calmly in cover without vibrating back and forth.
pub struct BotPlanner<'a> {
    players: &'a [Player],
    grid: &'a Grid,
    bombs: &'a [Bomb],
    powerups: &'a [PowerUp],
    danger: &'a DangerMap,
}

impl<'a> BotPlanner<'a> {
    pub fn new(
        players: &'a [Player],
        grid: &'a Grid,
        bombs: &'a [Bomb],
        powerups: &'a [PowerUp],
        danger: &'a DangerMap,
    ) -> Self {
        Self {
            players,
            grid,
            bombs,
            powerups,
            danger,
        }
    }

    pub fn decide(&self, bot_idx: usize, dt: f64, rng: &mut Rng) -> (BotDecision, BotAiState) {
        let bot = &self.players[bot_idx];
        let cx = bot.tile_x();
        let cy = bot.tile_y();
        let danger_here = self.danger.time_at(cx, cy);
        let in_danger = danger_here.is_finite();

        let wait_interval = match bot.difficulty {
            Difficulty::Ruthless => 0.12,
            Difficulty::Smart => 0.18,
            Difficulty::Classic => 0.26,
        };

        let mut next_ai = bot.ai.clone();
        next_ai.think_timer = (next_ai.think_timer - dt).max(0.0);

        // 1. Continue an already-committed single-tile step until arrival (or emergency abort)
        if let (Some((tx, ty)), Some(dir)) = (next_ai.step_target, next_ai.target_dir) {
            next_ai.step_elapsed += dt;
            let arrived = Self::has_arrived(bot, tx, ty, dir);
            let goal_still_safe = !in_danger
                || next_ai
                    .goal_tile
                    .is_none_or(|(gx, gy)| !self.danger.time_at(gx, gy).is_finite());

            if !arrived
                && goal_still_safe
                && self.is_step_valid(bot, cx, cy, tx, ty, in_danger, danger_here, next_ai.step_elapsed)
            {
                let dec = self.steer_to_tile(bot, tx, ty, dir, false);
                return (dec, next_ai);
            }

            // Arrived cleanly or aborted due to obstacle/new threat
            next_ai.step_target = None;
            next_ai.target_dir = None;
            next_ai.step_elapsed = 0.0;
            if next_ai.goal_tile == Some((cx, cy)) {
                next_ai.goal_tile = None;
            }
            if !goal_still_safe {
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
        let (plan_dir, plan_goal, want_bomb) = self.compute_plan(bot, cx, cy, &next_ai, rng);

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
            next_ai.think_timer = wait_interval;
            (
                BotDecision {
                    move_dir: None,
                    plant_bomb: want_bomb,
                },
                next_ai,
            )
        }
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
        let target_danger = self.danger.time_at(tx, ty);
        if !in_danger {
            // Never walk into newly-appearing danger when we're safe
            !target_danger.is_finite()
        } else if !target_danger.is_finite() {
            true
        } else {
            // Stay on an escape corridor step as long as it won't blow up in our face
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

        // Align perpendicularly before turning into a tight corridor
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
        rng: &mut Rng,
    ) -> (Option<Direction>, Option<(i32, i32)>, bool) {
        let danger_here = self.danger.time_at(sx, sy);

        // 1. Escape active or impending blast danger
        if danger_here.is_finite() {
            // Keep heading toward our committed safe refuge if it is still safe and reachable
            if let Some((gx, gy)) = ai.goal_tile {
                if (gx, gy) != (sx, sy) && !self.danger.time_at(gx, gy).is_finite() {
                    if let Some((dir, goal)) =
                        self.bfs_to_goal(bot, (sx, sy), true, ai.last_dir, |x, y, _| {
                            x == gx && y == gy
                        })
                    {
                        return (Some(dir), Some(goal), false);
                    }
                }
            }
            if let Some((esc_dir, esc_goal)) =
                self.bfs_to_goal(bot, (sx, sy), true, ai.last_dir, |x, y, dist| {
                    let t = self.danger.time_at(x, y);
                    !t.is_finite() || (dist > 0 && t > danger_here + 0.45)
                })
            {
                return (Some(esc_dir), Some(esc_goal), false);
            }
            let mut best_dir = None;
            let mut best_time = danger_here + 0.05;
            for d in Self::ordered_dirs(ai.last_dir, bot.id) {
                let (dx, dy) = d.delta();
                let nx = sx + dx;
                let ny = sy + dy;
                if self.can_step(nx, ny, bot.id) && self.danger.time_at(nx, ny) > best_time {
                    best_time = self.danger.time_at(nx, ny);
                    best_dir = Some(d);
                }
            }
            let goal = best_dir.map(|d| {
                let (dx, dy) = d.delta();
                (sx + dx, sy + dy)
            });
            return (best_dir, goal, false);
        }

        // 2. Plant bomb if a valuable target is in range and a guaranteed escape path exists
        let bomb_here = self.bombs.iter().any(|b| !b.exploded && b.x == sx && b.y == sy);
        if bot.active_bombs < bot.max_bombs
            && !bomb_here
            && self.has_valuable_target(bot, sx, sy)
        {
            if let Some((esc_dir, esc_goal)) =
                self.find_safe_escape_if_bomb(bot, sx, sy, ai.last_dir)
            {
                if bot.difficulty == Difficulty::Classic && rng.next_f64() > 0.80 {
                    // Brief human-like hesitation on Classic without pacing away
                    return (None, None, false);
                }
                return (Some(esc_dir), Some(esc_goal), true);
            }
        }

        // 3. Collect nearby safe power-ups (with goal persistence)
        if !self.powerups.is_empty() {
            let max_dist = if bot.difficulty == Difficulty::Classic { 7 } else { 12 };
            if let Some((gx, gy)) = ai.goal_tile {
                if (gx, gy) != (sx, sy)
                    && !self.danger.time_at(gx, gy).is_finite()
                    && self.has_collectible_powerup(gx, gy)
                {
                    if let Some((pu_dir, pu_goal)) =
                        self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, |x, y, dist| {
                            dist <= max_dist && x == gx && y == gy
                        })
                    {
                        return (Some(pu_dir), Some(pu_goal), false);
                    }
                }
            }
            if let Some((pu_dir, pu_goal)) =
                self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, |x, y, dist| {
                    dist > 0
                        && dist <= max_dist
                        && !self.danger.time_at(x, y).is_finite()
                        && self.has_collectible_powerup(x, y)
                })
            {
                return (Some(pu_dir), Some(pu_goal), false);
            }
        }

        // If all bombs are currently deployed and no safe power-ups are available,
        // wait calmly in cover instead of pacing back and forth until a bomb detonates.
        if bot.active_bombs >= bot.max_bombs {
            return (None, None, false);
        }

        // 4. Hunt opponents or destructible blocks (with goal persistence, only targeting safe bomb spots)
        if let Some((gx, gy)) = ai.goal_tile {
            if (gx, gy) != (sx, sy)
                && !self.danger.time_at(gx, gy).is_finite()
                && self.has_valuable_target(bot, gx, gy)
                && self.find_safe_escape_if_bomb(bot, gx, gy, ai.last_dir).is_some()
            {
                if let Some((hunt_dir, hunt_goal)) =
                    self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, |x, y, _| {
                        x == gx && y == gy
                    })
                {
                    return (Some(hunt_dir), Some(hunt_goal), false);
                }
            }
        }
        if let Some((hunt_dir, hunt_goal)) =
            self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, |x, y, dist| {
                dist > 0
                    && !self.danger.time_at(x, y).is_finite()
                    && self.has_valuable_target(bot, x, y)
                    && self.find_safe_escape_if_bomb(bot, x, y, ai.last_dir).is_some()
            })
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
                        && !self.danger.time_at(gx, gy).is_finite()
                        && (gx - ox).abs() + (gy - oy).abs() < cur_dist
                    {
                        if let Some((dir, goal)) =
                            self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, |x, y, _| {
                                x == gx && y == gy
                            })
                        {
                            return (Some(dir), Some(goal), false);
                        }
                    }
                }
                if let Some((dir, goal)) =
                    self.bfs_to_goal(bot, (sx, sy), false, ai.last_dir, |x, y, dist| {
                        dist > 0
                            && !self.danger.time_at(x, y).is_finite()
                            && (x - ox).abs() + (y - oy).abs() < cur_dist
                    })
                {
                    return (Some(dir), Some(goal), false);
                }
            }
        }

        (None, None, false)
    }

    fn has_collectible_powerup(&self, x: i32, y: i32) -> bool {
        self.powerups.iter().any(|p| {
            p.x == x
                && p.y == y
                && matches!(
                    p.kind,
                    PowerUpType::Heart
                        | PowerUpType::Bomb
                        | PowerUpType::Lightning
                        | PowerUpType::Boot
                )
        })
    }

    fn has_valuable_target(&self, bot: &Player, x: i32, y: i32) -> bool {
        let range = bot.bomb_range as i32;
        for p in self.players {
            if !p.alive || p.id == bot.id {
                continue;
            }
            let px = p.perceived_tile_x();
            let py = p.perceived_tile_y();
            if px == x && (py - y).abs() <= range && self.clear_line(x, y, px, py) {
                return true;
            }
            if py == y && (px - x).abs() <= range && self.clear_line(x, y, px, py) {
                return true;
            }
            if bot.difficulty != Difficulty::Classic && (px - x).abs() + (py - y).abs() <= 2 {
                return true;
            }
        }

        let check_r = range.min(2);
        for d in Direction::ALL {
            let (dx, dy) = d.delta();
            for i in 1..=check_r {
                let nx = x + dx * i;
                let ny = y + dy * i;
                if !Grid::in_bounds(nx, ny) {
                    break;
                }
                match self.grid.get(nx, ny) {
                    Tile::Wall => break,
                    Tile::Block => return true,
                    Tile::Floor => {}
                }
            }
        }
        false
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

    fn find_safe_escape_if_bomb(
        &self,
        bot: &Player,
        bx: i32,
        by: i32,
        last_dir: Option<Direction>,
    ) -> Option<(Direction, (i32, i32))> {
        let mut new_blast = [[false; GRID_W]; GRID_H];
        new_blast[by as usize][bx as usize] = true;
        trace_rays(bx, by, bot.bomb_range, self.grid, |tx, ty| {
            new_blast[ty as usize][tx as usize] = true;
        });

        let speed = bot.speed();
        let max_steps = ((speed * 1.9) as usize).max(2);
        let mut visited = [[false; GRID_W]; GRID_H];
        visited[by as usize][bx as usize] = true;

        let mut queue: VecDeque<(i32, i32, Direction, usize)> = VecDeque::new();
        let dirs = Self::ordered_dirs(last_dir, bot.id);

        for d in dirs {
            let (dx, dy) = d.delta();
            let nx = bx + dx;
            let ny = by + dy;
            if !self.can_step(nx, ny, bot.id) || self.danger.time_at(nx, ny) < 0.65 {
                continue;
            }
            visited[ny as usize][nx as usize] = true;
            queue.push_back((nx, ny, d, 1));
        }

        while let Some((cx, cy, first_dir, dist)) = queue.pop_front() {
            if !new_blast[cy as usize][cx as usize] && !self.danger.time_at(cx, cy).is_finite() {
                return Some((first_dir, (cx, cy)));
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
                if self.danger.time_at(nx, ny) < ((dist + 1) as f64) / speed + 0.35 {
                    continue;
                }
                visited[ny as usize][nx as usize] = true;
                queue.push_back((nx, ny, first_dir, dist + 1));
            }
        }

        None
    }

    fn bfs_to_goal<F>(
        &self,
        bot: &Player,
        start: (i32, i32),
        allow_danger: bool,
        last_dir: Option<Direction>,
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
                let d_time = self.danger.time_at(nx, ny);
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
