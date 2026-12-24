use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::config::{Tile, GRID_H, GRID_W, SPRITE_PX};
use crate::entities::{Bomb, Explosion, Player, PowerUp};
use crate::game::{Game, GamePhase};
use crate::maps::{Grid, MapId, PopEffect};
use crate::rng::Rng;
use crate::sprites::SpriteAtlas;

/// Object-oriented 2.5D pixel-art canvas renderer for the 13x11 Teslatron arena and mini-map previews.
pub struct ArenaRenderer<'a> {
    ctx: CanvasRenderingContext2d,
    atlas: &'a SpriteAtlas,
    w: f64,
    h: f64,
    ts: f64,
}

impl<'a> ArenaRenderer<'a> {
    pub fn from_canvas(canvas: &HtmlCanvasElement, atlas: &'a SpriteAtlas) -> Option<Self> {
        let ctx_obj = canvas.get_context("2d").ok()??;
        let ctx: CanvasRenderingContext2d = ctx_obj.dyn_into().ok()?;
        ctx.set_image_smoothing_enabled(false);
        let w = canvas.width() as f64;
        let h = canvas.height() as f64;
        let ts = w / (GRID_W as f64);
        Some(Self { ctx, atlas, w, h, ts })
    }

    pub fn render_game(
        canvas: &HtmlCanvasElement,
        game: &Game,
        atlas: &'a SpriteAtlas,
        screen_shake: bool,
    ) {
        if let Some(renderer) = Self::from_canvas(canvas, atlas) {
            renderer.draw_frame(game, screen_shake);
        }
    }

    pub fn render_map_preview(canvas: &HtmlCanvasElement, map_id: MapId, atlas: &'a SpriteAtlas) {
        if let Some(renderer) = Self::from_canvas(canvas, atlas) {
            renderer.draw_map_preview(map_id);
        }
    }

    fn draw_frame(&self, game: &Game, screen_shake: bool) {
        self.ctx.save();
        if screen_shake && !game.paused && !game.is_preview_demo {
            if let Some((ox, oy)) = game.shake.offset() {
                self.ctx.set_fill_style_str("#000000");
                self.ctx.fill_rect(0.0, 0.0, self.w, self.h);
                let _ = self.ctx.translate(ox, oy);
            }
        }

        // World layers
        self.draw_tiles(&game.grid, self.ts, self.ts);
        if game.sudden_death.active {
            self.draw_sudden_death_edge(game.elapsed);
        }
        self.draw_corpses(&game.players);
        for pop in &game.grid.pop_effects {
            self.draw_block_pop(pop);
        }
        for pu in &game.powerups {
            self.draw_powerup(pu);
        }
        for bomb in &game.bombs {
            self.draw_bomb(bomb);
        }

        let mut alive_players: Vec<&Player> = game.players.iter().filter(|p| p.alive).collect();
        alive_players.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal));
        for p in &alive_players {
            let is_winner = game.phase == GamePhase::Finished && game.winner_id == Some(p.id);
            self.draw_robot(p, game.elapsed, is_winner);
        }
        if !game.is_preview_demo {
            self.draw_desync_phantoms(&alive_players);
        }

        for ex in &game.explosions {
            self.draw_explosion(ex, game.elapsed);
        }
        self.draw_sparks(game);

        self.ctx.restore();

        if game.is_preview_demo {
            return;
        }

        // Steady HUD layers (unaffected by camera shake)
        if game.nameplate_timer > 0.0 {
            let alpha = (game.nameplate_timer / 0.5).min(1.0);
            self.draw_nameplates(game, alpha);
        }
        self.draw_speech_bubbles(game);
        self.draw_arena_feed(game);
        if !game.chat_typing && !game.paused {
            self.draw_chat_hint();
        }
        if let Some(p1) = game.primary_human() {
            self.draw_hud_hearts(p1.lives, p1.heart_pop_timer);
        }
        self.draw_hud_timer(game.time_remaining, game.sudden_death.active);
        // [CUSTOM FEATURE] Retro arcade callout banner (First Blood / Double KO / Mega KO)
        self.draw_custom_callout(game);
        self.draw_phase_overlay(game);
    }

    fn draw_map_preview(&self, map_id: MapId) {
        let mut rng = Rng::from_seed(map_id.preview_seed());
        let grid = Grid::generate(map_id, &mut rng);
        let cell_w = self.w / (GRID_W as f64);
        let cell_h = self.h / (GRID_H as f64);

        self.draw_tiles(&grid, cell_w, cell_h);

        for &(px, py, kind) in &map_id.preset_powerups() {
            let sprite = if kind == crate::config::PowerUpType::Heart {
                &self.atlas.heart_hud
            } else {
                self.atlas.powerup_sprite(kind, 0)
            };
            let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                sprite,
                (px as f64) * cell_w + cell_w * 0.08,
                (py as f64) * cell_h + cell_h * 0.08,
                cell_w * 0.84,
                cell_h * 0.84,
            );
        }
    }

    fn draw_tiles(&self, grid: &Grid, cell_w: f64, cell_h: f64) {
        for y in 0..GRID_H {
            for x in 0..GRID_W {
                let sprite = match grid.tiles[y][x] {
                    Tile::Wall => &self.atlas.wall_tile,
                    Tile::Block => &self.atlas.block_tile,
                    Tile::Floor => {
                        if y > 0 {
                            match grid.tiles[y - 1][x] {
                                Tile::Wall => &self.atlas.sand_under_wall,
                                Tile::Block => &self.atlas.sand_under_block,
                                Tile::Floor => &self.atlas.sand_tile,
                            }
                        } else {
                            &self.atlas.sand_tile
                        }
                    }
                };
                let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    sprite,
                    (x as f64) * cell_w,
                    (y as f64) * cell_h,
                    cell_w,
                    cell_h,
                );
            }
        }
    }

    fn draw_sudden_death_edge(&self, elapsed: f64) {
        let pulse = 0.14 + (elapsed * 5.0).sin() * 0.07;
        self.ctx
            .set_fill_style_str(&format!("rgba(255, 60, 20, {pulse:.3})"));
        self.ctx.fill_rect(0.0, 0.0, self.w, self.ts * 0.22);
        self.ctx
            .fill_rect(0.0, self.h - self.ts * 0.22, self.w, self.ts * 0.22);
    }

    fn draw_corpses(&self, players: &[Player]) {
        for p in players {
            if !p.alive {
                if let Some((dx, dy)) = p.death_pos {
                    if let Some(set) = self.atlas.get_robot_set(p.suit.cache_key()) {
                        self.draw_tall_robot_sprite(&set.death[p.death_frame()], dx, dy);
                    }
                }
            }
        }
    }

    fn draw_block_pop(&self, pop: &PopEffect) {
        let progress = (1.0 - pop.timer / pop.duration).clamp(0.0, 0.999);
        let bubble_idx = ((progress * 3.0) as usize).min(2);
        let sparkle_idx = ((progress * 6.0) as usize).min(5);
        let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.atlas.pop_bubbles[bubble_idx],
            (pop.x as f64) * self.ts,
            (pop.y as f64) * self.ts,
            self.ts,
            self.ts,
        );
        let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.atlas.sparkles[sparkle_idx],
            (pop.x as f64) * self.ts,
            (pop.y as f64) * self.ts,
            self.ts,
            self.ts,
        );
    }

    fn draw_powerup(&self, pu: &PowerUp) {
        let sprite = self.atlas.powerup_sprite(pu.kind, pu.anim_frame());
        let dh = (self.ts * (32.0 / 33.0)).round();
        let oy = ((self.ts - dh) * 0.5).round();
        let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            sprite,
            ((pu.x as f64) * self.ts).round(),
            ((pu.y as f64) * self.ts + oy).round(),
            self.ts.round(),
            dh,
        );
    }

    fn draw_bomb(&self, bomb: &Bomb) {
        let sprite = &self.atlas.bomb_frames[bomb.sprite_index()];
        let scale = bomb.scale();
        let dw = (self.ts * scale).round();
        let dh = (self.ts * scale).round();
        // [CUSTOM FEATURE] Uses continuous render_pos() so kicked bombs glide smoothly across tiles
        let (bx, by) = bomb.render_pos();
        let ox = (bx * self.ts - (dw - self.ts) * 0.5).round();
        let oy = (by * self.ts - (dh - self.ts) * 0.5).round();
        let _ = self
            .ctx
            .draw_image_with_html_canvas_element_and_dw_and_dh(sprite, ox, oy, dw, dh);
    }

    fn draw_tall_robot_sprite(&self, sprite: &HtmlCanvasElement, gx: f64, gy: f64) {
        let scale = self.ts / (SPRITE_PX as f64);
        let dw = ((sprite.width() as f64) * scale).round();
        let dh = ((sprite.height() as f64) * scale).round();
        let px = (gx * self.ts + (self.ts - dw) * 0.5).round();
        let py = (gy * self.ts + self.ts - dh + self.ts * 0.04).round();
        let _ = self
            .ctx
            .draw_image_with_html_canvas_element_and_dw_and_dh(sprite, px, py, dw, dh);
    }

    fn draw_robot(&self, player: &Player, elapsed: f64, is_winner: bool) {
        let Some(set) = self.atlas.get_robot_set(player.suit.cache_key()) else {
            return;
        };

        let sprite = if is_winner {
            let f = ((elapsed * 4.5) as usize) % 3;
            &set.victory[f]
        } else if player.is_zapped() {
            let f = ((elapsed * 10.0) as usize) % 2;
            &set.zap[f]
        } else {
            set.walk_frame(player.direction, player.walk_frame())
        };

        self.draw_tall_robot_sprite(sprite, player.x, player.y);

        if !is_winner && player.is_invuln_sparking() {
            self.draw_invuln_static_sparks(player, elapsed);
        }
    }

    /// Crisp pixel-snapped cyan & white static sparks crackling around an invulnerable suit (no blinking).
    fn draw_invuln_static_sparks(&self, player: &Player, elapsed: f64) {
        let scale = (self.ts / (SPRITE_PX as f64)).round().max(1.0);
        let cx = ((player.x + 0.5) * self.ts).round();
        let cy = ((player.y + 0.34) * self.ts).round();
        let tick = ((elapsed * 9.5) as u32).wrapping_add(player.id.wrapping_mul(17));
        let count = if player.invuln_timer < 0.35 { 3 } else { 6 };

        // Deterministic pixel-snapped bolt & spark positions hugging the suit silhouette
        const ANCHORS: [(f64, f64, f64, f64); 12] = [
            (-14.0, -14.0, -11.0, -11.0),
            (13.0, -13.0, 10.0, -9.0),
            (-16.0, -2.0, -12.0, 1.0),
            (15.0, -1.0, 12.0, 3.0),
            (-13.0, 10.0, -10.0, 13.0),
            (12.0, 9.0, 9.0, 13.0),
            (-6.0, -20.0, -2.0, -18.0),
            (5.0, -19.0, 9.0, -16.0),
            (-15.0, -8.0, -12.0, -5.0),
            (14.0, -7.0, 11.0, -4.0),
            (-9.0, 15.0, -5.0, 17.0),
            (7.0, 15.0, 11.0, 12.0),
        ];

        for i in 0..count {
            let idx = ((tick.wrapping_mul(5).wrapping_add((i as u32).wrapping_mul(3))) as usize)
                % ANCHORS.len();
            let (ax, ay, bx, by) = ANCHORS[idx];
            let x1 = cx + ax * scale;
            let y1 = cy + ay * scale;
            let x2 = cx + bx * scale;
            let y2 = cy + by * scale;
            let mx = ((x1 + x2) * 0.5).round();
            let my = y1;

            // Bright electric cyan pixel arc (matches zap[0]/zap[1] #1ec2ff palette)
            self.ctx.set_fill_style_str("#1ec2ff");
            self.ctx.fill_rect(x1, y1, scale * 2.0, scale);
            self.ctx.fill_rect(mx, my, scale, (y2 - my).abs().max(scale));
            self.ctx.fill_rect(x2, y2, scale * 2.0, scale);

            // Crisp white hot-spark pixel highlight
            self.ctx.set_fill_style_str("#ffffff");
            if (tick.wrapping_add(i as u32)).is_multiple_of(2) {
                self.ctx.fill_rect(x1 + scale, y1, scale, scale);
            } else {
                self.ctx.fill_rect(x2, y2, scale, scale);
            }
        }
    }

    fn draw_desync_phantoms(&self, alive_players: &[&Player]) {
        for p in alive_players {
            if !p.is_bot
                && p.desync_active
                && p.is_moving
                && !p.is_zapped()
                && (p.remote_x - p.x).hypot(p.remote_y - p.y) > 0.28
            {
                if let Some(set) = self.atlas.get_robot_set(p.suit.cache_key()) {
                    let sp = set.walk_frame(p.desync_dir, p.walk_frame());
                    self.ctx.save();
                    self.ctx.set_global_alpha(0.36);
                    self.draw_tall_robot_sprite(sp, p.remote_x, p.remote_y);
                    self.ctx.restore();
                }
            }
        }
    }

    fn draw_explosion(&self, ex: &Explosion, elapsed: f64) {
        let progress = ex.progress();
        let alpha = if progress < 0.75 {
            1.0
        } else {
            (1.0 - (progress - 0.75) / 0.25).max(0.0)
        };
        let anim = ((elapsed * 10.5) as usize + ex.seed as usize) % 4;

        self.ctx.save();
        self.ctx.set_global_alpha(alpha);

        // 0 = Right (+x), 1 = Down (+y), 2 = Left (-x), 3 = Up (-y)
        for ray in &ex.rays {
            let dir_idx = match (ray.dx, ray.dy) {
                (1, 0) => 0usize,
                (0, 1) => 1usize,
                (-1, 0) => 2usize,
                _ => 3usize,
            };
            for step in 1..=ray.length {
                let tx = (ex.x + ray.dx * step) as f64;
                let ty = (ex.y + ray.dy * step) as f64;
                let sprite = if step == ray.length {
                    &self.atlas.beam_tip[dir_idx][anim]
                } else {
                    &self.atlas.beam_mid[dir_idx][anim]
                };
                let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    sprite,
                    tx * self.ts,
                    ty * self.ts,
                    self.ts,
                    self.ts,
                );
            }
        }

        let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.atlas.blast_center[anim],
            (ex.x as f64) * self.ts,
            (ex.y as f64) * self.ts,
            self.ts,
            self.ts,
        );
        self.ctx.restore();
    }

    fn draw_sparks(&self, game: &Game) {
        if game.sparks.is_empty() {
            return;
        }
        self.ctx.save();
        for s in &game.sparks {
            let a = (s.life / s.max_life).max(0.0);
            self.ctx.set_global_alpha(a);
            self.ctx
                .set_fill_style_str(if s.white { "#ffffff" } else { "#35c8ff" });
            let sz = (s.size * (self.ts / 55.0)).max(2.0);
            self.ctx
                .fill_rect(s.x * self.ts - sz / 2.0, s.y * self.ts - sz / 2.0, sz, sz);
        }
        self.ctx.restore();
    }

    fn draw_nameplates(&self, game: &Game, alpha: f64) {
        self.ctx.save();
        self.ctx.set_global_alpha(alpha);
        self.ctx.set_font(&format!(
            "bold {}px Verdana, Arial, sans-serif",
            (self.ts * 0.25).round() as i32
        ));
        self.ctx.set_text_align("center");
        self.ctx.set_text_baseline("middle");

        for p in &game.players {
            if !p.alive {
                continue;
            }
            let label = match p.local_player_index {
                Some(0) => "you",
                Some(1) => "P2",
                _ => p.name.as_str(),
            };
            let text_w = self.ctx.measure_text(label).map(|m| m.width()).unwrap_or(50.0);
            let box_w = text_w + 16.0;
            let box_h = (self.ts * 0.42).round();

            let mut cx = (p.x + 0.5) * self.ts;
            let mut cy = if p.y < 2.0 {
                (p.y + 1.38) * self.ts
            } else if (4.0..=7.0).contains(&p.y) {
                (p.y + 1.28) * self.ts
            } else {
                (p.y - 0.35) * self.ts
            };

            cx = cx.clamp(box_w / 2.0 + 6.0, self.w - box_w / 2.0 - 6.0);
            cy = cy.clamp(box_h / 2.0 + 6.0, self.h - box_h / 2.0 - 6.0);

            let bg = match p.local_player_index {
                Some(0) => "#f6e179",
                Some(1) => "#b6f2c2",
                _ => "#ffffff",
            };
            self.ctx.set_fill_style_str(bg);
            self.ctx.set_stroke_style_str("#222222");
            self.ctx.set_line_width(1.5);
            round_rect(&self.ctx, cx - box_w / 2.0, cy - box_h / 2.0, box_w, box_h, 4.0);
            self.ctx.fill();
            self.ctx.stroke();

            self.ctx.set_fill_style_str("#111111");
            let _ = self.ctx.fill_text(label, cx, cy + 0.5);
        }
        self.ctx.restore();
    }

    fn draw_hud_hearts(&self, lives: u8, heart_pop_timer: f64) {
        let scale = self.ts / (SPRITE_PX as f64);
        let hw = ((self.atlas.heart_hud.width() as f64) * scale).round();
        let hh = ((self.atlas.heart_hud.height() as f64) * scale).round();
        let gap = (self.ts * 0.10).round();
        let sx = (self.ts * 0.20).round();
        let sy = (self.ts * 0.20).round();
        for i in 0..lives {
            let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                &self.atlas.heart_hud,
                (sx + (i as f64) * (hw + gap)).round(),
                sy,
                hw,
                hh,
            );
        }
        if heart_pop_timer > 0.0 {
            let sprite = if heart_pop_timer > 0.28 {
                &self.atlas.heart_hud
            } else if heart_pop_timer > 0.14 {
                &self.atlas.heart_hud_med
            } else {
                &self.atlas.heart_hud_small
            };
            let pw = ((sprite.width() as f64) * scale).round();
            let ph = ((sprite.height() as f64) * scale).round();
            let slot_x = (sx + (lives as f64) * (hw + gap) + (hw - pw) * 0.5).round();
            let slot_y = (sy + (hh - ph) * 0.5).round();
            let _ = self
                .ctx
                .draw_image_with_html_canvas_element_and_dw_and_dh(sprite, slot_x, slot_y, pw, ph);
        }
    }

    fn draw_hud_timer(&self, seconds: f64, sudden_death: bool) {
        let s = (seconds.ceil() as i32).max(0);
        let text = format!("{}:{:02}", s / 60, s % 60);
        self.ctx.save();
        let font_px = (self.ts * 0.48).round() as i32;
        self.ctx.set_font(&format!(
            "bold {font_px}px Arial, Helvetica, \"Liberation Sans\", sans-serif"
        ));
        self.ctx.set_text_align("right");
        self.ctx.set_text_baseline("top");

        let x = (self.w - self.ts * 0.20).round();
        let y = (self.ts * 0.16).round();

        // Crisp 1px Java-applet outline + soft 1px drop shadow (avoids rough Canvas strokeText spikes)
        self.ctx.set_fill_style_str("rgba(0, 0, 0, 0.50)");
        let _ = self.ctx.fill_text(&text, x + 2.0, y + 2.0);
        self.ctx.set_fill_style_str("rgba(0, 0, 0, 0.78)");
        for &(ox, oy) in &[(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            let _ = self.ctx.fill_text(&text, x + ox, y + oy);
        }

        let flash = sudden_death && ((seconds * 4.0) as i32) % 2 == 0;
        self.ctx
            .set_fill_style_str(if flash { "#ff6448" } else { "#ffffff" });
        let _ = self.ctx.fill_text(&text, x, y);
        self.ctx.restore();
    }

    /// [CUSTOM FEATURE] Renders retro pixel-outlined arcade callouts (First Blood / Double KO / Mega KO).
    fn draw_custom_callout(&self, game: &Game) {
        let Some(ref callout) = game.custom_state.active_callout else {
            return;
        };
        if game.phase != GamePhase::Playing || game.paused {
            return;
        }
        let fade = (callout.timer / 0.35).min(1.0).clamp(0.0, 1.0);
        let slide_in = ((callout.max_timer - callout.timer) / 0.14).clamp(0.0, 1.0);
        let y = (self.ts * 1.15 - (1.0 - slide_in) * 14.0).round();

        self.ctx.save();
        self.ctx.set_global_alpha(fade);
        self.ctx.set_text_align("center");
        self.ctx.set_text_baseline("middle");
        self.ctx.set_line_join("round");

        self.ctx.set_font(&format!(
            "900 {}px Verdana, Arial, sans-serif",
            (self.ts * 0.46).round() as i32
        ));
        self.ctx.set_stroke_style_str("#000000");
        self.ctx.set_line_width(6.0);
        let _ = self.ctx.stroke_text(&callout.title, self.w * 0.5, y);
        self.ctx.set_fill_style_str(callout.color);
        let _ = self.ctx.fill_text(&callout.title, self.w * 0.5, y);

        self.ctx.set_font(&format!(
            "bold {}px Verdana, Arial, sans-serif",
            (self.ts * 0.22).round() as i32
        ));
        self.ctx.set_line_width(4.0);
        let sub_y = y + (self.ts * 0.34).round();
        let _ = self.ctx.stroke_text(&callout.subtitle, self.w * 0.5, sub_y);
        self.ctx.set_fill_style_str("#ffffff");
        let _ = self.ctx.fill_text(&callout.subtitle, self.w * 0.5, sub_y);
        self.ctx.restore();
    }

    fn draw_phase_overlay(&self, game: &Game) {
        if game.paused {
            self.ctx.save();
            self.ctx.set_fill_style_str("rgba(10, 14, 18, 0.45)");
            self.ctx.fill_rect(0.0, 0.0, self.w, self.h);
            self.ctx.restore();
            self.draw_center_banner("PAUSED", Some("Press P or ESC to resume"), false);
        } else if game.phase == GamePhase::Countdown {
            let num = (game.countdown_timer.ceil() as i32).max(1);
            self.draw_center_banner(&num.to_string(), Some("get ready!"), true);
        } else if game.go_timer > 0.0 {
            self.draw_center_banner("GO!", None, true);
        } else if game.sudden_death.banner_timer > 0.0 && game.phase == GamePhase::Playing {
            self.draw_center_banner("SUDDEN DEATH!", Some("walls are closing in!"), false);
        } else if game.phase == GamePhase::Finished {
            self.draw_center_banner(&game.winner_message, Some("click Rematch to play again"), false);
        }
    }

    fn draw_center_banner(&self, main_text: &str, sub_text: Option<&str>, big: bool) {
        self.ctx.save();
        self.ctx.set_text_align("center");
        self.ctx.set_text_baseline("middle");
        self.ctx.set_line_join("round");

        let main_sz = (self.ts * if big { 1.38 } else { 0.86 }).round() as i32;
        self.ctx
            .set_font(&format!("900 {main_sz}px Verdana, Arial, sans-serif"));
        self.ctx.set_line_width(if big { 10.0 } else { 8.0 });
        self.ctx.set_stroke_style_str("#000000");
        let main_y = self.h / 2.0 - if sub_text.is_some() { self.ts * 0.18 } else { 0.0 };
        let _ = self.ctx.stroke_text(main_text, self.w / 2.0, main_y);
        self.ctx.set_fill_style_str("#ffffff");
        let _ = self.ctx.fill_text(main_text, self.w / 2.0, main_y);

        if let Some(sub) = sub_text {
            let sub_sz = (self.ts * 0.34).round() as i32;
            self.ctx
                .set_font(&format!("bold {sub_sz}px Verdana, Arial, sans-serif"));
            self.ctx.set_line_width(5.0);
            self.ctx.set_stroke_style_str("#000000");
            let _ = self
                .ctx
                .stroke_text(sub, self.w / 2.0, self.h / 2.0 + self.ts * 0.52);
            self.ctx.set_fill_style_str("#ffffff");
            let _ = self
                .ctx
                .fill_text(sub, self.w / 2.0, self.h / 2.0 + self.ts * 0.52);
        }

        self.ctx.restore();
    }

    fn draw_speech_bubbles(&self, game: &Game) {
        self.ctx.save();
        let font_px = (self.ts * 0.23).round() as i32;
        self.ctx
            .set_font(&format!("bold {font_px}px Verdana, Arial, sans-serif"));
        self.ctx.set_text_align("center");
        self.ctx.set_text_baseline("middle");

        for p in &game.players {
            let Some(ref text) = p.speech_text else {
                continue;
            };
            let alpha = (p.speech_timer / 0.5).min(1.0);
            self.ctx.set_global_alpha(alpha);

            let lines = wrap_bubble_lines(text, 22);
            let max_line_w = lines
                .iter()
                .map(|l| self.ctx.measure_text(l).map(|m| m.width()).unwrap_or(40.0))
                .fold(0.0_f64, f64::max);
            let line_h = (font_px as f64) + 3.0;
            let box_w = (max_line_w + 18.0).max(38.0);
            let box_h = (lines.len() as f64 * line_h + 10.0).max((self.ts * 0.44).round());

            let rx = (p.x + 0.5) * self.ts;
            let tail_up = p.y < 1.3;
            let ry = if tail_up {
                (p.y + 1.24) * self.ts + box_h * 0.5
            } else {
                (p.y - 0.34) * self.ts - box_h * 0.5
            };
            let cx = rx.clamp(box_w / 2.0 + 6.0, self.w - box_w / 2.0 - 6.0);

            self.ctx.set_fill_style_str("#ffffff");
            self.ctx.set_stroke_style_str("#111111");
            self.ctx.set_line_width(2.0);
            draw_speech_bubble_path(
                &self.ctx,
                (cx - box_w / 2.0, ry - box_h / 2.0),
                (box_w, box_h),
                rx,
                tail_up,
            );
            self.ctx.fill();
            self.ctx.stroke();

            self.ctx.set_fill_style_str("#000000");
            let start_y = ry - ((lines.len() as f64 - 1.0) * line_h) * 0.5 + 0.5;
            for (idx, line) in lines.iter().enumerate() {
                let _ = self
                    .ctx
                    .fill_text(line, cx, start_y + (idx as f64) * line_h);
            }
        }
        self.ctx.restore();
    }

    fn draw_arena_feed(&self, game: &Game) {
        if game.arena_feed.is_empty() {
            return;
        }
        self.ctx.save();
        let font_px = (self.ts * 0.22).round() as i32;
        self.ctx
            .set_font(&format!("bold {font_px}px Verdana, Arial, sans-serif"));
        self.ctx.set_text_align("left");
        self.ctx.set_text_baseline("bottom");
        self.ctx.set_line_join("round");
        self.ctx.set_line_width(3.0);

        let line_h = (self.ts * 0.30).round();
        let base_y = self.h - (self.ts * 0.56);
        let total = game.arena_feed.len();
        for (idx, (msg, timer)) in game.arena_feed.iter().enumerate() {
            let alpha = (*timer / 0.9).min(1.0);
            self.ctx.set_global_alpha(alpha);
            let y = base_y - ((total - 1 - idx) as f64) * line_h;
            self.ctx.set_stroke_style_str("#000000");
            let _ = self.ctx.stroke_text(msg, 10.0, y);
            self.ctx.set_fill_style_str("#fff7c2");
            let _ = self.ctx.fill_text(msg, 10.0, y);
        }
        self.ctx.restore();
    }

    fn draw_chat_hint(&self) {
        let text = "Press ENTER to chat";
        self.ctx.save();
        let font_px = (self.ts * 0.22).round() as i32;
        self.ctx
            .set_font(&format!("bold {font_px}px Verdana, Arial, sans-serif"));
        self.ctx.set_text_align("center");
        self.ctx.set_text_baseline("bottom");
        self.ctx.set_line_join("round");
        self.ctx.set_line_width(3.5);
        self.ctx.set_stroke_style_str("#000000");
        let y = self.h - 8.0;
        let _ = self.ctx.stroke_text(text, self.w / 2.0, y);
        self.ctx.set_fill_style_str("#ffffff");
        let _ = self.ctx.fill_text(text, self.w / 2.0, y);
        self.ctx.restore();
    }
}

fn wrap_bubble_lines(text: &str, max_chars: usize) -> Vec<String> {
    if text.chars().count() <= max_chars {
        return vec![text.to_string()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cur_len = cur.chars().count();
        let word_len = word.chars().count();
        if cur_len > 0 && cur_len + 1 + word_len > max_chars {
            lines.push(std::mem::take(&mut cur));
            if lines.len() >= 2 {
                break;
            }
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() && lines.len() < 2 {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(text.chars().take(max_chars).collect());
    }
    lines
}

fn draw_speech_bubble_path(
    ctx: &CanvasRenderingContext2d,
    origin: (f64, f64),
    size: (f64, f64),
    tail_x: f64,
    tail_up: bool,
) {
    let (x, y) = origin;
    let (w, h) = size;
    let r = 6.0;
    let tx = tail_x.clamp(x + r + 5.0, x + w - r - 5.0);
    ctx.begin_path();
    ctx.move_to(x + r, y);
    if tail_up {
        ctx.line_to(tx - 4.0, y);
        ctx.line_to(tx, y - 7.0);
        ctx.line_to(tx + 4.0, y);
    }
    ctx.line_to(x + w - r, y);
    ctx.quadratic_curve_to(x + w, y, x + w, y + r);
    ctx.line_to(x + w, y + h - r);
    ctx.quadratic_curve_to(x + w, y + h, x + w - r, y + h);
    if !tail_up {
        ctx.line_to(tx + 4.0, y + h);
        ctx.line_to(tx, y + h + 7.0);
        ctx.line_to(tx - 4.0, y + h);
    }
    ctx.line_to(x + r, y + h);
    ctx.quadratic_curve_to(x, y + h, x, y + h - r);
    ctx.line_to(x, y + r);
    ctx.quadratic_curve_to(x, y, x + r, y);
    ctx.close_path();
}

fn round_rect(ctx: &CanvasRenderingContext2d, x: f64, y: f64, w: f64, h: f64, r: f64) {
    ctx.begin_path();
    ctx.move_to(x + r, y);
    ctx.line_to(x + w - r, y);
    ctx.quadratic_curve_to(x + w, y, x + w, y + r);
    ctx.line_to(x + w, y + h - r);
    ctx.quadratic_curve_to(x + w, y + h, x + w - r, y + h);
    ctx.line_to(x + r, y + h);
    ctx.quadratic_curve_to(x, y + h, x, y + h - r);
    ctx.line_to(x, y + r);
    ctx.quadratic_curve_to(x, y, x + r, y);
    ctx.close_path();
}
