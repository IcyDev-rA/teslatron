use crate::config::{
    Difficulty, Direction, FaceConfig, PowerUpType, SuitColor, BASE_SPEED, BOMB_FUSE,
    BOMB_PASS_THROUGH_DIST, CHAIN_DELAY, DEATH_ANIM_DURATION, EXPLOSION_DURATION, MAX_BOMBS,
    MAX_LIVES, MAX_RANGE, MAX_SPEED_LVL, SPEED_STEP, START_BOMBS, START_LIVES, START_RANGE,
    START_SPEED_LVL,
};

#[derive(Debug, Clone)]
pub struct SeatConfig {
    pub id: u32,
    pub name: String,
    pub is_bot: bool,
    pub is_host: bool,
    pub local_player_index: Option<u8>, // Some(0) = P1, Some(1) = P2, None = Bot
    pub difficulty: Difficulty,
    pub suit: SuitColor,
    pub face: FaceConfig,
}

#[derive(Debug, Clone)]
pub struct BotAiState {
    pub think_timer: f64,
    pub target_dir: Option<Direction>,
    /// Next single-tile waypoint the bot has committed to reaching before re-planning
    pub step_target: Option<(i32, i32)>,
    /// Multi-tile destination tile for goal persistence across steps
    pub goal_tile: Option<(i32, i32)>,
    /// Most recent movement direction (prefers straight travel and avoids 180-degree jitter)
    pub last_dir: Option<Direction>,
    /// Watchdog timer for the current committed step
    pub step_elapsed: f64,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub id: u32,
    pub seat_index: usize,
    pub name: String,
    pub suit: SuitColor,
    pub face: FaceConfig,
    pub is_bot: bool,
    pub local_player_index: Option<u8>,
    pub difficulty: Difficulty,

    pub x: f64,
    pub y: f64,
    /// Other players' / remote view position (preserves the classic half-tile block walk desync glitch)
    pub remote_x: f64,
    pub remote_y: f64,
    pub desync_active: bool,
    pub desync_dir: Direction,
    pub corner_sliding: bool,
    pub direction: Direction,
    pub is_moving: bool,
    pub walk_phase: f64,

    pub max_bombs: u8,
    pub active_bombs: u8,
    pub bomb_range: u8,
    pub lives: u8,
    pub speed_level: u8,

    pub alive: bool,
    pub death_pos: Option<(f64, f64)>,
    pub death_elapsed: f64,
    pub invuln_timer: f64,
    pub hurt_flash: f64,
    pub heart_pop_timer: f64,
    pub eliminations: u32,
    pub speech_text: Option<String>,
    pub speech_timer: f64,

    pub ai: BotAiState,
}

impl Player {
    pub fn from_seat(
        seat: &SeatConfig,
        seat_index: usize,
        sx: i32,
        sy: i32,
        dir: Direction,
        initial_delay: f64,
    ) -> Self {
        Self {
            id: seat.id,
            seat_index,
            name: seat.name.clone(),
            suit: seat.suit.clone(),
            face: seat.face,
            is_bot: seat.is_bot,
            local_player_index: seat.local_player_index,
            difficulty: seat.difficulty,
            x: sx as f64,
            y: sy as f64,
            remote_x: sx as f64,
            remote_y: sy as f64,
            desync_active: false,
            desync_dir: dir,
            corner_sliding: false,
            direction: dir,
            is_moving: false,
            walk_phase: 0.0,
            max_bombs: START_BOMBS,
            active_bombs: 0,
            bomb_range: START_RANGE,
            lives: START_LIVES,
            speed_level: START_SPEED_LVL,
            alive: true,
            death_pos: None,
            death_elapsed: 0.0,
            invuln_timer: 0.0,
            hurt_flash: 0.0,
            heart_pop_timer: 0.0,
            eliminations: 0,
            speech_text: None,
            speech_timer: 0.0,
            ai: BotAiState {
                think_timer: initial_delay,
                target_dir: None,
                step_target: None,
                goal_tile: None,
                last_dir: None,
                step_elapsed: 0.0,
            },
        }
    }

    pub fn is_zapped(&self) -> bool {
        self.hurt_flash > 0.0
    }

    pub fn speed(&self) -> f64 {
        BASE_SPEED + ((self.speed_level.saturating_sub(1)) as f64) * SPEED_STEP
    }

    pub fn tile_x(&self) -> i32 {
        self.x.round() as i32
    }

    pub fn tile_y(&self) -> i32 {
        self.y.round() as i32
    }

    /// Position as seen by other players / bots (advances past blocks during the half-tile walk glitch)
    pub fn perceived_pos(&self) -> (f64, f64) {
        if self.desync_active {
            (self.remote_x, self.remote_y)
        } else {
            (self.x, self.y)
        }
    }

    pub fn perceived_tile_x(&self) -> i32 {
        self.perceived_pos().0.round() as i32
    }

    pub fn perceived_tile_y(&self) -> i32 {
        self.perceived_pos().1.round() as i32
    }

    /// Snap other players' view back to the true local position (called on stop walking or taking damage)
    pub fn reset_desync(&mut self) {
        self.desync_active = false;
        self.remote_x = self.x;
        self.remote_y = self.y;
    }

    pub fn collect_powerup(&mut self, kind: PowerUpType) {
        match kind {
            PowerUpType::Bomb => self.max_bombs = (self.max_bombs + 1).min(MAX_BOMBS),
            PowerUpType::Lightning => self.bomb_range = (self.bomb_range + 1).min(MAX_RANGE),
            PowerUpType::Boot => self.speed_level = (self.speed_level + 1).min(MAX_SPEED_LVL),
            PowerUpType::Heart => self.lives = (self.lives + 1).min(MAX_LIVES),
        }
    }

    /// 5-frame ping-pong walk animation matching graphics.gif (frame 2 = standing neutral)
    pub fn walk_frame(&self) -> usize {
        if !self.is_moving {
            return 2;
        }
        const CYCLE: [usize; 8] = [2, 1, 0, 1, 2, 3, 4, 3];
        CYCLE[(self.walk_phase as usize) % CYCLE.len()]
    }

    /// 5-frame charred crumble death animation (0..4, rests permanently on crater frame 4)
    pub fn death_frame(&self) -> usize {
        let p = (self.death_elapsed / DEATH_ANIM_DURATION).clamp(0.0, 1.0);
        ((p * 4.0).floor() as usize).min(4)
    }

    /// True during post-zap invulnerability when crackling cyan static sparks surround the suit.
    pub fn is_invuln_sparking(&self) -> bool {
        self.invuln_timer > 0.0 && self.hurt_flash <= 0.0
    }
}

#[derive(Debug, Clone)]
pub struct Bomb {
    pub x: i32,
    pub y: i32,
    pub owner_id: u32,
    pub range: u8,
    pub fuse: f64,
    pub max_fuse: f64,
    pub chain_timer: Option<f64>,
    pub exploded: bool,
    pub pass_through_ids: Vec<u32>,
    /// [CUSTOM FEATURE] Smooth corridor sliding state when kicked under `CustomRules::kick_bombs`.
    pub custom_slide: Option<crate::custom::BombSlideState>,
}

impl Bomb {
    pub fn new(x: i32, y: i32, owner_id: u32, range: u8, players: &[Player]) -> Self {
        let pass_through_ids = players
            .iter()
            .filter(|p| {
                p.alive
                    && (p.x - x as f64).abs() < BOMB_PASS_THROUGH_DIST
                    && (p.y - y as f64).abs() < BOMB_PASS_THROUGH_DIST
            })
            .map(|p| p.id)
            .collect();
        Self {
            x,
            y,
            owner_id,
            range,
            fuse: BOMB_FUSE,
            max_fuse: BOMB_FUSE,
            chain_timer: None,
            exploded: false,
            pass_through_ids,
            custom_slide: None,
        }
    }

    /// Returns continuous `(x, y)` coordinates for rendering (tracks kicked sliding bombs smoothly).
    pub fn render_pos(&self) -> (f64, f64) {
        if let Some(slide) = self.custom_slide {
            (slide.fx, slide.fy)
        } else {
            (self.x as f64, self.y as f64)
        }
    }

    pub fn can_pass(&self, player_id: u32) -> bool {
        self.pass_through_ids.contains(&player_id)
    }

    pub fn trigger_chain(&mut self) -> bool {
        if !self.exploded && self.chain_timer.is_none() {
            self.chain_timer = Some(CHAIN_DELAY);
            true
        } else {
            false
        }
    }

    pub fn sprite_index(&self) -> usize {
        let progress = 1.0 - self.fuse.max(0.0) / self.max_fuse;
        let freq = 3.0 + progress * 5.5;
        let phase = ((self.max_fuse - self.fuse) * freq) as usize;
        // Cycle cleanly across the 3 authentic bomb blink frames (0, 1, 2, 1)
        const SEQ: [usize; 4] = [0, 1, 2, 1];
        SEQ[phase % 4]
    }

    pub fn scale(&self) -> f64 {
        let progress = 1.0 - self.fuse.max(0.0) / self.max_fuse;
        if progress < 0.60 {
            return 1.0;
        }
        let pulse = ((self.max_fuse - self.fuse) * 14.0).sin() * 0.045 * ((progress - 0.60) / 0.40);
        1.0 + pulse
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ExplosionRay {
    pub dx: i32,
    pub dy: i32,
    pub vertical: bool,
    pub length: i32,
}

#[derive(Debug, Clone)]
pub struct Explosion {
    pub id: u64,
    pub x: i32,
    pub y: i32,
    pub owner_id: u32,
    pub timer: f64,
    pub duration: f64,
    pub seed: u32,
    pub tiles: Vec<(i32, i32)>,
    pub rays: Vec<ExplosionRay>,
}

impl Explosion {
    pub fn new(
        id: u64,
        x: i32,
        y: i32,
        owner_id: u32,
        seed: u32,
        tiles: Vec<(i32, i32)>,
        rays: Vec<ExplosionRay>,
    ) -> Self {
        Self {
            id,
            x,
            y,
            owner_id,
            timer: EXPLOSION_DURATION,
            duration: EXPLOSION_DURATION,
            seed,
            tiles,
            rays,
        }
    }

    pub fn progress(&self) -> f64 {
        1.0 - self.timer.max(0.0) / self.duration
    }
}

#[derive(Debug, Clone)]
pub struct PowerUp {
    pub x: i32,
    pub y: i32,
    pub kind: PowerUpType,
    /// ID of the exact explosion that uncovered this power-up (immune only to that single blast).
    pub origin_explosion_id: Option<u64>,
    pub age: f64,
}

impl PowerUp {
    pub fn new(x: i32, y: i32, kind: PowerUpType, origin_explosion_id: Option<u64>) -> Self {
        Self {
            x,
            y,
            kind,
            origin_explosion_id,
            age: 0.0,
        }
    }

    pub fn update(&mut self, dt: f64) {
        self.age += dt;
    }

    pub fn anim_frame(&self) -> usize {
        ((self.age * 4.5) as usize) % 3
    }
}

#[derive(Debug, Clone)]
pub struct Spark {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub max_life: f64,
    pub size: f64,
    pub white: bool,
}
