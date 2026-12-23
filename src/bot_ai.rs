use std::collections::VecDeque;

use crate::config::{Difficulty, Direction, PowerUpType, Tile, CHAIN_DELAY, GRID_H, GRID_W};
use crate::entities::{Bomb, Explosion, Player, PowerUp};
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

fn can_bot_step(tx: i32, ty: i32, bot_id: u32, grid: &Grid, bombs: &[Bomb], dm: &DangerMap) -> bool {
    if !Grid::in_bounds(tx, ty) {
        return false;
    }
    if grid.is_solid(tx, ty) {
        return false;
    }
    if let Some(b) = bombs.iter().find(|b| !b.exploded && b.x == tx && b.y == ty) {
        if !b.can_pass(bot_id) {
            return false;
        }
    }
    if dm.active_fire[ty as usize][tx as usize] {
        return false;
    }
    true
}

pub fn decide_bot(
    bot_idx: usize,
    dt: f64,
    players: &[Player],
    grid: &Grid,
    bombs: &[Bomb],
    powerups: &[PowerUp],
    dm: &DangerMap,
    rng: &mut Rng,
) -> (BotDecision, f64, Option<Direction>) {
    let bot = &players[bot_idx];
    let cx = bot.tile_x();
    let cy = bot.tile_y();
    let danger_here = dm.danger[cy as usize][cx as usize];
    let centered = (bot.x - cx as f64).abs() < 0.16 && (bot.y - cy as f64).abs() < 0.16;

    let think_interval = match bot.difficulty {
        Difficulty::Ruthless => 0.04,
        Difficulty::Smart => 0.08,
        Difficulty::Classic => 0.14,
    };

    let mut next_think = bot.ai.think_timer - dt;
    let mut target_dir = bot.ai.target_dir;
    let in_danger = danger_here.is_finite();

    if !in_danger && next_think > 0.0 && target_dir.is_some() {
        let dec = follow_dir(bot, target_dir, false, dm);
        return (dec, next_think, target_dir);
    }

    if in_danger || next_think <= 0.0 || centered {
        next_think = think_interval;
        let (plan_dir, want_bomb) = compute_plan(bot_idx, cx, cy, players, grid, bombs, powerups, dm, rng);
        target_dir = plan_dir;
        let dec = follow_dir(bot, plan_dir, want_bomb, dm);
        return (dec, next_think, target_dir);
    }

    let dec = follow_dir(bot, target_dir, false, dm);
    (dec, next_think, target_dir)
}

fn follow_dir(bot: &Player, dir: Option<Direction>, plant_bomb: bool, dm: &DangerMap) -> BotDecision {
    let Some(d) = dir else {
        return BotDecision { move_dir: None, plant_bomb };
    };
    let (dx, dy) = d.delta();
    let cx = bot.tile_x();
    let cy = bot.tile_y();
    let nx = cx + dx;
    let ny = cy + dy;

    if Grid::in_bounds(nx, ny)
        && dm.active_fire[ny as usize][nx as usize]
        && !dm.active_fire[cy as usize][cx as usize]
    {
        return BotDecision { move_dir: None, plant_bomb: false };
    }

    // Center perpendicularly before turning into a tight corridor
    if dx != 0 && (bot.y - cy as f64).abs() > 0.22 {
        let align = if cy as f64 > bot.y { Direction::Down } else { Direction::Up };
        return BotDecision { move_dir: Some(align), plant_bomb };
    }
    if dy != 0 && (bot.x - cx as f64).abs() > 0.22 {
        let align = if cx as f64 > bot.x { Direction::Right } else { Direction::Left };
        return BotDecision { move_dir: Some(align), plant_bomb };
    }

    BotDecision { move_dir: Some(d), plant_bomb }
}

fn compute_plan(
    bot_idx: usize,
    sx: i32,
    sy: i32,
    players: &[Player],
    grid: &Grid,
    bombs: &[Bomb],
    powerups: &[PowerUp],
    dm: &DangerMap,
    rng: &mut Rng,
) -> (Option<Direction>, bool) {
    let bot = &players[bot_idx];
    let danger_here = dm.danger[sy as usize][sx as usize];

    // 1. ESCAPE DANGER
    if danger_here.is_finite() {
        if let Some(esc) = bfs_first_dir(
            bot,
            sx,
            sy,
            grid,
            bombs,
            dm,
            true,
            rng,
            |x, y, dist| {
                let t = dm.danger[y as usize][x as usize];
                !t.is_finite() || (dist > 0 && t > danger_here + 0.45)
            },
        ) {
            return (Some(esc), false);
        }
        let mut best_dir = None;
        let mut best_time = danger_here;
        for d in Direction::ALL {
            let (dx, dy) = d.delta();
            let nx = sx + dx;
            let ny = sy + dy;
            if can_bot_step(nx, ny, bot.id, grid, bombs, dm) && dm.danger[ny as usize][nx as usize] > best_time {
                best_time = dm.danger[ny as usize][nx as usize];
                best_dir = Some(d);
            }
        }
        return (best_dir, false);
    }

    // 2. PLANT BOMB IF VALUABLE TARGET IN RANGE AND GUARANTEED ESCAPE EXISTS
    let bomb_here = bombs.iter().any(|b| !b.exploded && b.x == sx && b.y == sy);
    if bot.active_bombs < bot.max_bombs && !bomb_here && has_valuable_target(bot, sx, sy, players, grid) {
        if let Some(esc) = find_safe_escape_if_bomb(bot, sx, sy, grid, bombs, dm, rng) {
            let chance = match bot.difficulty {
                Difficulty::Ruthless => 0.96,
                Difficulty::Smart => 0.85,
                Difficulty::Classic => 0.68,
            };
            if rng.next_f64() < chance {
                return (Some(esc), true);
            }
        }
    }

    // 3. COLLECT NEARBY SAFE POWER-UPS
    if !powerups.is_empty() {
        let max_dist = if bot.difficulty == Difficulty::Classic { 7 } else { 12 };
        if let Some(pu_dir) = bfs_first_dir(
            bot,
            sx,
            sy,
            grid,
            bombs,
            dm,
            false,
            rng,
            |x, y, dist| {
                if dist == 0 || dist > max_dist {
                    return false;
                }
                if dm.danger[y as usize][x as usize].is_finite() {
                    return false;
                }
                powerups.iter().any(|p| p.x == x && p.y == y && matches!(p.kind, PowerUpType::Heart | PowerUpType::Bomb | PowerUpType::Lightning | PowerUpType::Boot))
            },
        ) {
            return (Some(pu_dir), false);
        }
    }

    // 4. HUNT OPPONENTS OR DESTRUCTIBLE BLOCKS
    if let Some(hunt_dir) = bfs_first_dir(
        bot,
        sx,
        sy,
        grid,
        bombs,
        dm,
        false,
        rng,
        |x, y, dist| {
            dist > 0
                && !dm.danger[y as usize][x as usize].is_finite()
                && has_valuable_target(bot, x, y, players, grid)
        },
    ) {
        return (Some(hunt_dir), false);
    }

    // 5. PATROL TOWARD NEAREST ALIVE OPPONENT (uses perceived/remote position so half-tile desync fools opponents!)
    if let Some(opp) = players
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
        let mut best_dir = None;
        let mut best_score = f64::INFINITY;
        for d in Direction::ALL {
            let (dx, dy) = d.delta();
            let nx = sx + dx;
            let ny = sy + dy;
            if !can_bot_step(nx, ny, bot.id, grid, bombs, dm) {
                continue;
            }
            if dm.danger[ny as usize][nx as usize].is_finite() {
                continue;
            }
            let score = ((nx - ox).abs() + (ny - oy).abs()) as f64 + rng.next_f64() * 0.6;
            if score < best_score {
                best_score = score;
                best_dir = Some(d);
            }
        }
        return (best_dir, false);
    }

    (None, false)
}

fn has_valuable_target(bot: &Player, x: i32, y: i32, players: &[Player], grid: &Grid) -> bool {
    let range = bot.bomb_range as i32;
    for p in players {
        if !p.alive || p.id == bot.id {
            continue;
        }
        let px = p.perceived_tile_x();
        let py = p.perceived_tile_y();
        if px == x && (py - y).abs() <= range && clear_line(x, y, px, py, grid) {
            return true;
        }
        if py == y && (px - x).abs() <= range && clear_line(x, y, px, py, grid) {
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
            match grid.get(nx, ny) {
                Tile::Wall => break,
                Tile::Block => return true,
                Tile::Floor => {}
            }
        }
    }
    false
}

fn clear_line(x0: i32, y0: i32, x1: i32, y1: i32, grid: &Grid) -> bool {
    let dx = (x1 - x0).signum();
    let dy = (y1 - y0).signum();
    let mut cx = x0 + dx;
    let mut cy = y0 + dy;
    while cx != x1 || cy != y1 {
        if grid.is_solid(cx, cy) {
            return false;
        }
        cx += dx;
        cy += dy;
    }
    true
}

fn find_safe_escape_if_bomb(
    bot: &Player,
    bx: i32,
    by: i32,
    grid: &Grid,
    bombs: &[Bomb],
    dm: &DangerMap,
    rng: &mut Rng,
) -> Option<Direction> {
    let mut new_blast = [[false; GRID_W]; GRID_H];
    new_blast[by as usize][bx as usize] = true;
    trace_rays(bx, by, bot.bomb_range, grid, |tx, ty| {
        new_blast[ty as usize][tx as usize] = true;
    });

    let speed = bot.speed();
    let max_steps = ((speed * 1.9) as usize).max(2);
    let mut visited = [[false; GRID_W]; GRID_H];
    visited[by as usize][bx as usize] = true;

    let mut queue: VecDeque<(i32, i32, Direction, usize)> = VecDeque::new();
    let mut dirs = Direction::ALL;
    rng.shuffle(&mut dirs);

    for d in dirs {
        let (dx, dy) = d.delta();
        let nx = bx + dx;
        let ny = by + dy;
        if !can_bot_step(nx, ny, bot.id, grid, bombs, dm) {
            continue;
        }
        if dm.danger[ny as usize][nx as usize] < 0.65 {
            continue;
        }
        visited[ny as usize][nx as usize] = true;
        queue.push_back((nx, ny, d, 1));
    }

    while let Some((cx, cy, first_dir, dist)) = queue.pop_front() {
        if !new_blast[cy as usize][cx as usize] && !dm.danger[cy as usize][cx as usize].is_finite() {
            return Some(first_dir);
        }
        if dist >= max_steps {
            continue;
        }
        for d in Direction::ALL {
            let (dx, dy) = d.delta();
            let nx = cx + dx;
            let ny = cy + dy;
            if !can_bot_step(nx, ny, bot.id, grid, bombs, dm) {
                continue;
            }
            if visited[ny as usize][nx as usize] {
                continue;
            }
            if dm.danger[ny as usize][nx as usize] < ((dist + 1) as f64) / speed + 0.35 {
                continue;
            }
            visited[ny as usize][nx as usize] = true;
            queue.push_back((nx, ny, first_dir, dist + 1));
        }
    }

    None
}

fn bfs_first_dir<F>(
    bot: &Player,
    sx: i32,
    sy: i32,
    grid: &Grid,
    bombs: &[Bomb],
    dm: &DangerMap,
    allow_danger: bool,
    rng: &mut Rng,
    goal: F,
) -> Option<Direction>
where
    F: Fn(i32, i32, usize) -> bool,
{
    let mut visited = [[false; GRID_W]; GRID_H];
    visited[sy as usize][sx as usize] = true;
    let mut queue: VecDeque<(i32, i32, Option<Direction>, usize)> = VecDeque::new();
    queue.push_back((sx, sy, None, 0));
    let speed = bot.speed();

    while let Some((cx, cy, first_dir, dist)) = queue.pop_front() {
        if dist > 0 && goal(cx, cy, dist) {
            return first_dir;
        }
        if dist >= 18 {
            continue;
        }
        let mut dirs = Direction::ALL;
        if dist == 0 {
            rng.shuffle(&mut dirs);
        }
        for d in dirs {
            let (dx, dy) = d.delta();
            let nx = cx + dx;
            let ny = cy + dy;
            if !can_bot_step(nx, ny, bot.id, grid, bombs, dm) {
                continue;
            }
            if visited[ny as usize][nx as usize] {
                continue;
            }
            let d_time = dm.danger[ny as usize][nx as usize];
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
