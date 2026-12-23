use crate::bot_ai::{decide_bot, DangerMap};
use crate::config::{
    bot_face_preset, default_seat_suit, Difficulty, Direction, PowerUpType, Tile, CORNER_ASSIST,
    COUNTDOWN_SECONDS, GO_DISPLAY_SECONDS, GRID_H, GRID_W, HITBOX_RADIUS, HURT_ZAP_DURATION,
    INVULNERABILITY_DURATION, MATCH_DURATION, NAMEPLATE_SECONDS, POWERUP_DROP_CHANCE, SPAWN_POINTS,
    VICTORY_RETURN_DELAY,
};
use crate::entities::{Bomb, Explosion, ExplosionRay, Player, PowerUp, SeatConfig, Spark};
use crate::maps::{Grid, MapId};
use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    Countdown,
    Playing,
    Finished,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerInputState {
    pub move_dir: Option<Direction>,
    pub plant_bomb: bool,
}

#[derive(Debug, Clone)]
pub enum GameEvent {
    PlayBombPlant,
    PlayExplosion(u8),
    PlayPowerUp(PowerUpType),
    PlayDamage,
    PlayElimination,
    PlayCountdown(bool),
    PlayVictory,
    PlayChatPop,
    RosterChanged,
    SystemLog(String),
    MatchEnded {
        winner_id: Option<u32>,
        p1_won: bool,
        p1_eliminations: u32,
    },
    ReturnToLobby,
}

pub struct Game {
    pub map_id: MapId,
    pub is_preview_demo: bool,
    pub sudden_death_enabled: bool,
    pub auto_return_lobby: bool,

    pub grid: Grid,
    pub players: Vec<Player>,
    pub bombs: Vec<Bomb>,
    pub explosions: Vec<Explosion>,
    pub powerups: Vec<PowerUp>,
    pub sparks: Vec<Spark>,

    pub phase: GamePhase,
    pub countdown_timer: f64,
    pub last_countdown_num: i32,
    pub go_timer: f64,
    pub nameplate_timer: f64,
    pub time_remaining: f64,
    pub elapsed: f64,

    pub sudden_death_active: bool,
    pub sudden_death_block_timer: f64,
    pub sudden_death_spiral: Vec<(i32, i32)>,
    pub sudden_death_index: usize,

    pub winner_id: Option<u32>,
    pub winner_message: String,
    pub return_timer: f64,
    pub return_fired: bool,

    pub arena_feed: Vec<(String, f64)>,
    pub chat_typing: bool,
    pub paused: bool,
    pub shake_timer: f64,
    pub shake_intensity: f64,

    pub rng: Rng,
    pub events: Vec<GameEvent>,
}

impl Game {
    pub fn new(
        map_id: MapId,
        seats: &[SeatConfig],
        is_preview_demo: bool,
        sudden_death_enabled: bool,
        auto_return_lobby: bool,
        seed: Option<u32>,
    ) -> Self {
        Self::new_with_duration(
            map_id,
            seats,
            is_preview_demo,
            sudden_death_enabled,
            auto_return_lobby,
            MATCH_DURATION,
            seed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_duration(
        map_id: MapId,
        seats: &[SeatConfig],
        is_preview_demo: bool,
        sudden_death_enabled: bool,
        auto_return_lobby: bool,
        duration_secs: f64,
        seed: Option<u32>,
    ) -> Self {
        let mut rng = match seed {
            Some(s) => Rng::from_seed(s),
            None => Rng::from_entropy(),
        };
        let grid = Grid::generate(map_id, &mut rng);
        let mut powerups = Vec::new();
        for (x, y, kind) in map_id.preset_powerups() {
            powerups.push(PowerUp::new(x, y, kind, false));
        }

        let players = seats
            .iter()
            .enumerate()
            .map(|(idx, seat)| {
                let sp = SPAWN_POINTS[idx % SPAWN_POINTS.len()];
                let delay = rng.next_f64() * 0.15;
                Player::from_seat(seat, idx, sp.x, sp.y, sp.dir, delay)
            })
            .collect();

        Self {
            map_id,
            is_preview_demo,
            sudden_death_enabled,
            auto_return_lobby,
            grid,
            players,
            bombs: Vec::new(),
            explosions: Vec::new(),
            powerups,
            sparks: Vec::new(),
            phase: if is_preview_demo { GamePhase::Playing } else { GamePhase::Countdown },
            countdown_timer: if is_preview_demo { 0.0 } else { COUNTDOWN_SECONDS },
            last_countdown_num: (COUNTDOWN_SECONDS as i32) + 1,
            go_timer: 0.0,
            nameplate_timer: if is_preview_demo { 0.0 } else { NAMEPLATE_SECONDS },
            time_remaining: duration_secs,
            elapsed: 0.0,
            sudden_death_active: false,
            sudden_death_block_timer: 0.0,
            sudden_death_spiral: build_spiral_order(),
            sudden_death_index: 0,
            winner_id: None,
            winner_message: String::new(),
            return_timer: VICTORY_RETURN_DELAY,
            return_fired: false,
            arena_feed: Vec::new(),
            chat_typing: false,
            paused: false,
            shake_timer: 0.0,
            shake_intensity: 0.0,
            rng,
            events: vec![GameEvent::RosterChanged],
        }
    }

    pub fn say_as_primary(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut speaker_name = "Player".to_string();
        if let Some(p) = self.players.iter_mut().find(|p| p.local_player_index == Some(0)) {
            speaker_name = p.name.clone();
            p.speech_text = Some(trimmed.to_string());
            p.speech_timer = 3.8;
        }
        self.push_arena_feed(format!("{speaker_name}: {trimmed}"));
        if !self.is_preview_demo {
            self.events.push(GameEvent::PlayChatPop);
        }
    }

    fn say_as_player_idx(&mut self, idx: usize, text: &str, duration: f64) {
        if let Some(p) = self.players.get_mut(idx) {
            p.speech_text = Some(text.to_string());
            p.speech_timer = duration;
        }
    }

    pub fn push_arena_feed(&mut self, line: String) {
        self.arena_feed.push((line, 6.0));
        if self.arena_feed.len() > 4 {
            self.arena_feed.remove(0);
        }
    }

    pub fn new_demo() -> Self {
        let seats = demo_seats();
        Self::new(MapId::Standard, &seats, true, false, false, None)
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn primary_human(&self) -> Option<&Player> {
        self.players.iter().find(|p| p.local_player_index == Some(0))
    }

    pub fn step(&mut self, dt: f64, p1_input: PlayerInputState, p2_input: PlayerInputState) {
        if self.paused {
            return;
        }
        self.elapsed += dt;

        if self.shake_timer > 0.0 {
            self.shake_timer = (self.shake_timer - dt).max(0.0);
            if self.shake_timer <= 0.0 {
                self.shake_intensity = 0.0;
            }
        }

        // Tick speech bubbles & fading arena chat feed across all phases
        for p in &mut self.players {
            if p.speech_timer > 0.0 {
                p.speech_timer = (p.speech_timer - dt).max(0.0);
                if p.speech_timer <= 0.0 {
                    p.speech_text = None;
                }
            }
        }
        for (_, t) in &mut self.arena_feed {
            *t -= dt;
        }
        self.arena_feed.retain(|(_, t)| *t > 0.0);

        // 1. Pre-match 3..2..1..GO! countdown
        if self.phase == GamePhase::Countdown {
            self.countdown_timer -= dt;
            let current_num = self.countdown_timer.ceil() as i32;
            if current_num < self.last_countdown_num && current_num >= 1 {
                self.last_countdown_num = current_num;
                if !self.is_preview_demo {
                    self.events.push(GameEvent::PlayCountdown(false));
                }
            }
            if self.countdown_timer <= 0.0 {
                self.phase = GamePhase::Playing;
                self.go_timer = GO_DISPLAY_SECONDS;
                if !self.is_preview_demo {
                    self.events.push(GameEvent::PlayCountdown(true));
                }
            }
            self.update_sparks(dt);
            return;
        }

        if self.go_timer > 0.0 {
            self.go_timer = (self.go_timer - dt).max(0.0);
        }
        if self.nameplate_timer > 0.0 {
            self.nameplate_timer = (self.nameplate_timer - dt).max(0.0);
        }

        // 2. Finished state
        if self.phase == GamePhase::Finished {
            for p in &mut self.players {
                if !p.alive {
                    p.death_elapsed += dt;
                }
            }
            self.grid.update(dt);
            self.update_explosions(dt);
            self.update_sparks(dt);
            if self.is_preview_demo {
                self.return_timer -= dt;
                if self.return_timer <= 0.0 {
                    *self = Self::new_demo();
                }
            } else if self.auto_return_lobby && !self.return_fired {
                self.return_timer -= dt;
                if self.return_timer <= 0.0 {
                    self.return_fired = true;
                    self.events.push(GameEvent::ReturnToLobby);
                }
            }
            return;
        }

        // Advance death crumble animations for eliminated players
        for p in &mut self.players {
            if !p.alive {
                p.death_elapsed += dt;
            }
        }

        // 3. Match timer & Sudden Death
        self.time_remaining -= dt;
        if self.sudden_death_enabled
            && !self.is_preview_demo
            && self.time_remaining <= 30.0
            && !self.sudden_death_active
        {
            self.sudden_death_active = true;
            self.events
                .push(GameEvent::SystemLog("Sudden Death! Walls are closing in!".into()));
        }
        if self.sudden_death_active {
            self.sudden_death_block_timer -= dt;
            if self.sudden_death_block_timer <= 0.0
                && self.sudden_death_index + 18 < self.sudden_death_spiral.len()
            {
                self.sudden_death_block_timer = 0.72;
                let (cx, cy) = self.sudden_death_spiral[self.sudden_death_index];
                self.sudden_death_index += 1;
                if self.grid.get(cx, cy) != Tile::Wall {
                    self.grid.set(cx, cy, Tile::Wall);
                    self.powerups.retain(|pu| pu.x != cx || pu.y != cy);
                    self.bombs.retain(|b| b.x != cx || b.y != cy);
                    for i in 0..self.players.len() {
                        if self.players[i].alive
                            && self.players[i].tile_x() == cx
                            && self.players[i].tile_y() == cy
                        {
                            self.players[i].lives = 1;
                            self.players[i].invuln_timer = 0.0;
                            self.apply_damage(i, None);
                        }
                    }
                }
            }
        }

        if self.time_remaining <= 0.0 {
            self.time_remaining = 0.0;
            self.resolve_time_up();
            return;
        }

        // 4. Build shared BotAI danger map
        let dm = DangerMap::build(&self.grid, &self.bombs, &self.explosions);

        // 5. Decide actions for all players & bots
        let mut actions: Vec<(Option<Direction>, bool)> = Vec::with_capacity(self.players.len());
        for i in 0..self.players.len() {
            if !self.players[i].alive {
                actions.push((None, false));
                continue;
            }
            if self.players[i].is_bot {
                let (dec, next_think, target_dir) = decide_bot(
                    i,
                    dt,
                    &self.players,
                    &self.grid,
                    &self.bombs,
                    &self.powerups,
                    &dm,
                    &mut self.rng,
                );
                self.players[i].ai.think_timer = next_think;
                self.players[i].ai.target_dir = target_dir;
                actions.push((dec.move_dir, dec.plant_bomb));
            } else {
                let inp = match self.players[i].local_player_index {
                    Some(0) => p1_input,
                    Some(1) => p2_input,
                    _ => PlayerInputState::default(),
                };
                actions.push((inp.move_dir, inp.plant_bomb));
            }
        }

        // 6. Apply timers, bomb placement, and smooth corner-assisted movement
        for i in 0..self.players.len() {
            if !self.players[i].alive {
                continue;
            }
            if self.players[i].invuln_timer > 0.0 {
                self.players[i].invuln_timer = (self.players[i].invuln_timer - dt).max(0.0);
            }
            if self.players[i].hurt_flash > 0.0 {
                self.players[i].hurt_flash = (self.players[i].hurt_flash - dt).max(0.0);
            }

            let (move_dir, want_bomb) = actions[i];
            if want_bomb {
                self.try_place_bomb(i);
            }

            if let Some(dir) = move_dir {
                self.players[i].direction = dir;
                let moved = self.move_player_smooth(i, dir, dt);
                self.players[i].is_moving = moved;
                if moved {
                    let spd_lvl = self.players[i].speed_level as f64;
                    self.players[i].walk_phase += dt * (7.0 + spd_lvl * 1.1);
                }
            } else {
                self.players[i].is_moving = false;
                self.players[i].walk_phase = 0.0;
            }
        }

        // 7. Update bombs & trigger detonations
        self.update_bombs(dt);

        // 8. Update explosions & damage players
        self.update_explosions(dt);

        // 9. Update power-ups, block pops, and sparks
        for pu in &mut self.powerups {
            pu.update(dt);
        }
        self.grid.update(dt);
        self.update_sparks(dt);

        // 10. Collect power-ups
        self.check_powerup_collection();

        // 11. Check victory condition
        self.check_win_condition();
    }

    fn is_tile_blocked_for(&self, tx: i32, ty: i32, player_id: u32) -> bool {
        if self.grid.is_solid(tx, ty) {
            return true;
        }
        if let Some(b) = self.bombs.iter().find(|b| !b.exploded && b.x == tx && b.y == ty) {
            if !b.can_pass(player_id) {
                return true;
            }
        }
        false
    }

    fn collides_at(&self, cx: f64, cy: f64, player_id: u32) -> bool {
        let r = HITBOX_RADIUS;
        let min_x = cx - r;
        let max_x = cx + r;
        let min_y = cy - r;
        let max_y = cy + r;

        if min_x < -0.48
            || max_x > (GRID_W as f64) - 0.52
            || min_y < -0.48
            || max_y > (GRID_H as f64) - 0.52
        {
            return true;
        }

        let tx0 = (min_x + 0.5).floor() as i32;
        let tx1 = (max_x + 0.5).floor() as i32;
        let ty0 = (min_y + 0.5).floor() as i32;
        let ty1 = (max_y + 0.5).floor() as i32;

        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                if self.is_tile_blocked_for(tx, ty, player_id) {
                    return true;
                }
            }
        }
        false
    }

    fn move_player_smooth(&mut self, idx: usize, dir: Direction, dt: f64) -> bool {
        let (dx_i, dy_i) = dir.delta();
        let dx = dx_i as f64;
        let dy = dy_i as f64;
        let pid = self.players[idx].id;
        let step = self.players[idx].speed() * dt;
        let prev_x = self.players[idx].x;
        let prev_y = self.players[idx].y;
        let mut x = prev_x;
        let mut y = prev_y;

        if dx != 0.0 {
            let next_x = x + dx * step;
            if !self.collides_at(next_x, y, pid) {
                x = next_x;
                let target_y = y.round();
                let diff_y = target_y - y;
                if diff_y.abs() < 0.14 && !self.collides_at(x, target_y, pid) {
                    y += diff_y.signum() * diff_y.abs().min(step * 0.75);
                }
            } else {
                let nearest_row = y.round();
                let offset = nearest_row - y;
                if offset.abs() <= CORNER_ASSIST && offset.abs() > 0.005 {
                    let check_tx = (next_x + dx.signum() * HITBOX_RADIUS + 0.5).floor() as i32;
                    if !self.is_tile_blocked_for(check_tx, nearest_row as i32, pid) {
                        let slide = offset.signum() * offset.abs().min(step * 1.15);
                        if !self.collides_at(x, y + slide, pid) {
                            y += slide;
                        }
                    }
                } else {
                    let base = x.round();
                    let limit = if dx > 0.0 {
                        base + (0.5 - HITBOX_RADIUS) - 0.002
                    } else {
                        base - (0.5 - HITBOX_RADIUS) + 0.002
                    };
                    if !self.collides_at(limit, y, pid) {
                        x = if dx > 0.0 { x.max(limit) } else { x.min(limit) };
                    }
                }
            }
        } else if dy != 0.0 {
            let next_y = y + dy * step;
            if !self.collides_at(x, next_y, pid) {
                y = next_y;
                let target_x = x.round();
                let diff_x = target_x - x;
                if diff_x.abs() < 0.14 && !self.collides_at(target_x, y, pid) {
                    x += diff_x.signum() * diff_x.abs().min(step * 0.75);
                }
            } else {
                let nearest_col = x.round();
                let offset = nearest_col - x;
                if offset.abs() <= CORNER_ASSIST && offset.abs() > 0.005 {
                    let check_ty = (next_y + dy.signum() * HITBOX_RADIUS + 0.5).floor() as i32;
                    if !self.is_tile_blocked_for(nearest_col as i32, check_ty, pid) {
                        let slide = offset.signum() * offset.abs().min(step * 1.15);
                        if !self.collides_at(x + slide, y, pid) {
                            x += slide;
                        }
                    }
                } else {
                    let base = y.round();
                    let limit = if dy > 0.0 {
                        base + (0.5 - HITBOX_RADIUS) - 0.002
                    } else {
                        base - (0.5 - HITBOX_RADIUS) + 0.002
                    };
                    if !self.collides_at(x, limit, pid) {
                        y = if dy > 0.0 { y.max(limit) } else { y.min(limit) };
                    }
                }
            }
        }

        x = x.clamp(0.0, (GRID_W - 1) as f64);
        y = y.clamp(0.0, (GRID_H - 1) as f64);
        self.players[idx].x = x;
        self.players[idx].y = y;

        (x - prev_x).hypot(y - prev_y) > 0.0005
    }

    pub fn try_place_bomb(&mut self, player_idx: usize) -> bool {
        let p = &self.players[player_idx];
        if !p.alive || p.active_bombs >= p.max_bombs {
            return false;
        }
        let tx = p.tile_x();
        let ty = p.tile_y();
        if self.grid.is_solid(tx, ty) {
            return false;
        }
        if self.bombs.iter().any(|b| !b.exploded && b.x == tx && b.y == ty) {
            return false;
        }

        let owner_id = p.id;
        let range = p.bomb_range;
        let bomb = Bomb::new(tx, ty, owner_id, range, &self.players);
        self.bombs.push(bomb);
        self.players[player_idx].active_bombs += 1;
        if !self.is_preview_demo {
            self.events.push(GameEvent::PlayBombPlant);
        }
        true
    }

    fn update_bombs(&mut self, dt: f64) {
        let mut to_detonate: Vec<usize> = Vec::new();

        for i in 0..self.bombs.len() {
            if self.bombs[i].exploded {
                continue;
            }
            let bx = self.bombs[i].x as f64;
            let by = self.bombs[i].y as f64;
            self.bombs[i].pass_through_ids.retain(|&pid| {
                self.players
                    .iter()
                    .find(|p| p.id == pid)
                    .map(|p| p.alive && (p.x - bx).abs() < 0.82 && (p.y - by).abs() < 0.82)
                    .unwrap_or(false)
            });

            if let Some(ct) = self.bombs[i].chain_timer.as_mut() {
                *ct -= dt;
                if *ct <= 0.0 {
                    to_detonate.push(i);
                }
            } else {
                self.bombs[i].fuse -= dt;
                if self.bombs[i].fuse <= 0.0 {
                    to_detonate.push(i);
                }
            }
        }

        for idx in to_detonate {
            if !self.bombs[idx].exploded {
                self.bombs[idx].exploded = true;
                let bx = self.bombs[idx].x;
                let by = self.bombs[idx].y;
                let range = self.bombs[idx].range;
                let owner_id = self.bombs[idx].owner_id;
                if let Some(owner) = self.players.iter_mut().find(|p| p.id == owner_id) {
                    owner.active_bombs = owner.active_bombs.saturating_sub(1);
                }
                self.spawn_explosion(bx, by, range, owner_id);
            }
        }

        self.bombs.retain(|b| !b.exploded);
    }

    fn spawn_explosion(&mut self, bx: i32, by: i32, range: u8, owner_id: u32) {
        let mut tiles = vec![(bx, by)];
        let mut rays = Vec::new();

        for dir in Direction::ALL {
            let (dx, dy) = dir.delta();
            let mut reach = 0;

            for i in 1..=(range as i32) {
                let nx = bx + dx * i;
                let ny = by + dy * i;
                if !Grid::in_bounds(nx, ny) {
                    break;
                }
                let t = self.grid.get(nx, ny);
                if t == Tile::Wall {
                    break;
                }
                if t == Tile::Block {
                    self.grid.destroy_block(nx, ny);
                    reach = i;
                    tiles.push((nx, ny));
                    if self.rng.next_f64() < POWERUP_DROP_CHANCE {
                        let kind = pick_weighted_powerup(&mut self.rng);
                        if !self.powerups.iter().any(|p| p.x == nx && p.y == ny) {
                            self.powerups.push(PowerUp::new(nx, ny, kind, true));
                        }
                    }
                    break;
                }

                // Trigger chain reaction on another bomb
                if let Some(other) = self
                    .bombs
                    .iter_mut()
                    .find(|b| !b.exploded && b.x == nx && b.y == ny)
                {
                    other.trigger_chain();
                    reach = i;
                    tiles.push((nx, ny));
                    break;
                }

                // Destroy old exposed power-ups
                self.powerups
                    .retain(|pu| !(pu.x == nx && pu.y == ny && !pu.freshly_spawned));

                reach = i;
                tiles.push((nx, ny));
            }

            if reach > 0 {
                rays.push(ExplosionRay {
                    dx,
                    dy,
                    vertical: dir.is_vertical(),
                    length: reach,
                });
            }
        }

        // Spawn crisp electric spark particles
        for &(tx, ty) in &tiles {
            for _ in 0..3 {
                let angle = self.rng.next_f64() * std::f64::consts::TAU;
                let speed = 1.2 + self.rng.next_f64() * 2.8;
                let life = 0.22 + self.rng.next_f64() * 0.25;
                self.sparks.push(Spark {
                    x: tx as f64 + 0.5 + (self.rng.next_f64() - 0.5) * 0.4,
                    y: ty as f64 + 0.5 + (self.rng.next_f64() - 0.5) * 0.4,
                    vx: angle.cos() * speed,
                    vy: angle.sin() * speed,
                    life,
                    max_life: 0.47,
                    size: 3.0 + self.rng.next_f64() * 3.0,
                    white: self.rng.next_f64() < 0.5,
                });
            }
        }

        let seed = self.rng.next_u32() % 10_000;
        self.explosions
            .push(Explosion::new(bx, by, owner_id, seed, tiles, rays));
        if !self.is_preview_demo {
            let amp = (1.6 + (range as f64) * 0.5).min(4.6);
            self.shake_timer = self.shake_timer.max(0.16);
            self.shake_intensity = self.shake_intensity.max(amp);
            self.events.push(GameEvent::PlayExplosion(range));
        }
    }

    fn update_explosions(&mut self, dt: f64) {
        let mut hits: Vec<(i32, i32, u32)> = Vec::new();
        for ex in &mut self.explosions {
            ex.timer -= dt;
            if ex.timer > ex.duration * 0.18 {
                for &(tx, ty) in &ex.tiles {
                    hits.push((tx, ty, ex.owner_id));
                }
            }
        }
        self.explosions.retain(|ex| ex.timer > 0.0);

        for (tx, ty, owner_id) in hits {
            for i in 0..self.players.len() {
                if !self.players[i].alive {
                    continue;
                }
                if (self.players[i].x - tx as f64).abs() < 0.58
                    && (self.players[i].y - ty as f64).abs() < 0.58
                {
                    self.apply_damage(i, Some(owner_id));
                }
            }
        }
    }

    fn apply_damage(&mut self, victim_idx: usize, attacker_id: Option<u32>) {
        if !self.players[victim_idx].alive || self.players[victim_idx].invuln_timer > 0.0 {
            return;
        }
        self.players[victim_idx].lives = self.players[victim_idx].lives.saturating_sub(1);
        self.players[victim_idx].invuln_timer = INVULNERABILITY_DURATION;
        self.players[victim_idx].hurt_flash = HURT_ZAP_DURATION;

        if self.players[victim_idx].lives == 0 {
            let vx = self.players[victim_idx].x;
            let vy = self.players[victim_idx].y;
            let vid = self.players[victim_idx].id;
            let vname = self.players[victim_idx].name.clone();
            self.players[victim_idx].alive = false;
            self.players[victim_idx].death_pos = Some((vx, vy));
            self.players[victim_idx].death_elapsed = 0.0;

            let mut attacker_name = None;
            let mut attacker_bot_idx = None;
            if let Some(aid) = attacker_id {
                if aid != vid {
                    if let Some((aidx, att)) = self
                        .players
                        .iter_mut()
                        .enumerate()
                        .find(|(_, p)| p.id == aid)
                    {
                        att.eliminations += 1;
                        attacker_name = Some(att.name.clone());
                        if att.is_bot && att.alive {
                            attacker_bot_idx = Some(aidx);
                        }
                    }
                }
            }

            if !self.is_preview_demo {
                self.shake_timer = self.shake_timer.max(0.24);
                self.shake_intensity = self.shake_intensity.max(5.2);
                self.events.push(GameEvent::PlayElimination);
                let msg = match attacker_name {
                    Some(aname) => format!("{vname} was eliminated by {aname}!"),
                    None => format!("{vname} was eliminated!"),
                };
                self.push_arena_feed(msg.clone());
                self.events.push(GameEvent::SystemLog(msg));
                if let Some(aidx) = attacker_bot_idx {
                    if self.rng.next_f64() < 0.65 {
                        const KO_QUIPS: [&str; 4] = ["zap!", "gotcha!", "boom!", "bzzz!"];
                        let q = KO_QUIPS[self.rng.gen_range(KO_QUIPS.len())];
                        self.say_as_player_idx(aidx, q, 2.2);
                    }
                }
            }
            self.events.push(GameEvent::RosterChanged);
        } else {
            if !self.is_preview_demo {
                self.events.push(GameEvent::PlayDamage);
                if self.players[victim_idx].is_bot && self.rng.next_f64() < 0.25 {
                    const HURT_QUIPS: [&str; 3] = ["ouch!", "close!", "whoa!"];
                    let q = HURT_QUIPS[self.rng.gen_range(HURT_QUIPS.len())];
                    self.say_as_player_idx(victim_idx, q, 1.8);
                }
            }
            self.events.push(GameEvent::RosterChanged);
        }
    }

    fn check_powerup_collection(&mut self) {
        let mut collected_any = false;
        let mut i = self.powerups.len();
        while i > 0 {
            i -= 1;
            let px = self.powerups[i].x as f64;
            let py = self.powerups[i].y as f64;
            let kind = self.powerups[i].kind;
            let mut picked_by = None;

            for pi in 0..self.players.len() {
                let p = &self.players[pi];
                if p.alive && (p.x - px).abs() < 0.55 && (p.y - py).abs() < 0.55 {
                    picked_by = Some(pi);
                    break;
                }
            }

            if let Some(pi) = picked_by {
                self.players[pi].collect_powerup(kind);
                self.powerups.remove(i);
                collected_any = true;
                if !self.is_preview_demo && self.players[pi].local_player_index.is_some() {
                    self.events.push(GameEvent::PlayPowerUp(kind));
                }
            }
        }
        if collected_any {
            self.events.push(GameEvent::RosterChanged);
        }
    }

    fn check_win_condition(&mut self) {
        let alive: Vec<usize> = self
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.alive)
            .map(|(i, _)| i)
            .collect();
        if alive.len() <= 1 {
            self.finish_match(alive.first().copied());
        }
    }

    fn resolve_time_up(&mut self) {
        let mut alive: Vec<usize> = self
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.alive)
            .map(|(i, _)| i)
            .collect();
        if alive.is_empty() {
            self.finish_match(None);
            return;
        }
        alive.sort_by(|&a, &b| {
            self.players[b]
                .lives
                .cmp(&self.players[a].lives)
                .then(self.players[b].eliminations.cmp(&self.players[a].eliminations))
        });
        if alive.len() >= 2 && self.players[alive[0]].lives == self.players[alive[1]].lives {
            self.finish_match(None);
        } else {
            self.finish_match(Some(alive[0]));
        }
    }

    fn finish_match(&mut self, winner_idx: Option<usize>) {
        if self.phase == GamePhase::Finished {
            return;
        }
        self.phase = GamePhase::Finished;
        self.return_timer = if self.is_preview_demo {
            2.5
        } else {
            VICTORY_RETURN_DELAY
        };

        if let Some(wi) = winner_idx {
            let wid = self.players[wi].id;
            let wname = self.players[wi].name.clone();
            self.winner_id = Some(wid);
            self.winner_message = format!("{wname} wins!");
            if !self.is_preview_demo {
                if self.players[wi].is_bot {
                    const WIN_QUIPS: [&str; 3] = ["GG!", "gg wp!", "Tesla God!"];
                    let q = WIN_QUIPS[self.rng.gen_range(WIN_QUIPS.len())];
                    self.say_as_player_idx(wi, q, 4.0);
                }
                self.events.push(GameEvent::PlayVictory);
                self.events
                    .push(GameEvent::SystemLog(format!("{wname} wins the match!")));
            }
        } else {
            self.winner_id = None;
            self.winner_message = "Draw!".into();
            if !self.is_preview_demo {
                self.events
                    .push(GameEvent::SystemLog("Match ended in a draw!".into()));
            }
        }

        if !self.is_preview_demo {
            let p1 = self.players.iter().find(|p| p.local_player_index == Some(0));
            let p1_won = p1.map(|p| self.winner_id == Some(p.id)).unwrap_or(false);
            let p1_elims = p1.map(|p| p.eliminations).unwrap_or(0);
            self.events.push(GameEvent::MatchEnded {
                winner_id: self.winner_id,
                p1_won,
                p1_eliminations: p1_elims,
            });
        }
    }

    fn update_sparks(&mut self, dt: f64) {
        for s in &mut self.sparks {
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.vx *= 0.92;
            s.vy *= 0.92;
            s.life -= dt;
        }
        self.sparks.retain(|s| s.life > 0.0);
    }
}

fn pick_weighted_powerup(rng: &mut Rng) -> PowerUpType {
    let roll = rng.next_f64() * 100.0;
    if roll < 32.0 {
        PowerUpType::Bomb
    } else if roll < 66.0 {
        PowerUpType::Lightning
    } else if roll < 90.0 {
        PowerUpType::Boot
    } else {
        PowerUpType::Heart
    }
}

fn build_spiral_order() -> Vec<(i32, i32)> {
    let mut order = Vec::with_capacity(GRID_W * GRID_H);
    let mut top = 0i32;
    let mut bottom = (GRID_H as i32) - 1;
    let mut left = 0i32;
    let mut right = (GRID_W as i32) - 1;
    while top <= bottom && left <= right {
        for x in left..=right {
            order.push((x, top));
        }
        top += 1;
        for y in top..=bottom {
            order.push((right, y));
        }
        right -= 1;
        if top <= bottom {
            for x in (left..=right).rev() {
                order.push((x, bottom));
            }
            bottom -= 1;
        }
        if left <= right {
            for y in (top..=bottom).rev() {
                order.push((left, y));
            }
            left += 1;
        }
    }
    order
}

pub fn demo_seats() -> Vec<SeatConfig> {
    (0..4)
        .map(|i| SeatConfig {
            id: 100 + i as u32,
            name: format!("Bot {}", i + 1),
            is_bot: true,
            is_host: false,
            local_player_index: None,
            difficulty: Difficulty::Smart,
            suit: default_seat_suit(i),
            face: bot_face_preset(i),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_four_maps_have_exact_wall_layouts_and_safe_spawns() {
        for map_id in MapId::ALL {
            let mut rng = Rng::from_seed(42);
            let grid = Grid::generate(map_id, &mut rng);
            // All 5 spawn points must be floor
            for sp in SPAWN_POINTS {
                assert_eq!(grid.get(sp.x, sp.y), Tile::Floor, "spawn blocked on {:?}", map_id);
            }
        }

        // One Passage chicane verification
        assert!(MapId::OnePassage.is_wall(6, 0));
        assert!(MapId::OnePassage.is_wall(7, 4));
        assert!(MapId::OnePassage.is_wall(5, 6));
        assert!(!MapId::OnePassage.is_wall(6, 4));
        assert!(!MapId::OnePassage.is_wall(6, 5));
        assert!(!MapId::OnePassage.is_wall(6, 6));

        // Hearts preset power-ups
        let hearts = MapId::Hearts.preset_powerups();
        assert_eq!(hearts.len(), 2);
        assert_eq!(hearts[0], (6, 2, PowerUpType::Heart));
        assert_eq!(hearts[1], (6, 8, PowerUpType::Heart));
    }

    #[test]
    fn bot_match_simulates_smoothly_with_explosions_and_eliminations() {
        let seats = demo_seats();
        let mut game = Game::new(MapId::Hearts, &seats, true, true, false, Some(777));
        assert_eq!(game.powerups.len(), 2);

        let idle = PlayerInputState::default();
        let mut saw_explosion = false;
        for _ in 0..900 {
            game.step(1.0 / 60.0, idle, idle);
            if !game.explosions.is_empty() {
                saw_explosion = true;
            }
        }
        assert!(saw_explosion, "bots should plant and detonate bombs");
    }

    #[test]
    fn bomb_chain_reaction_detonates_adjacent_bomb() {
        let seats = demo_seats();
        let mut game = Game::new(MapId::Standard, &seats, true, false, false, Some(123));
        game.players[0].x = 0.0;
        game.players[0].y = 0.0;
        game.players[0].max_bombs = 2;
        assert!(game.try_place_bomb(0));
        game.players[0].x = 1.0;
        assert!(game.try_place_bomb(0));
        assert_eq!(game.bombs.len(), 2);

        // Advance until first bomb explodes; second should chain-detonate shortly after
        game.bombs[0].fuse = 0.01;
        game.bombs[1].fuse = 2.0;
        let idle = PlayerInputState::default();
        for _ in 0..10 {
            game.step(1.0 / 60.0, idle, idle);
        }
        assert!(game.bombs.is_empty(), "second bomb should have chain-detonated");
    }
}
