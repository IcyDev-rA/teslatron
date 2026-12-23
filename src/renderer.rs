use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::config::{Tile, GRID_H, GRID_W, SPRITE_PX};
use crate::entities::{Bomb, Explosion, Player, PowerUp};
use crate::game::{Game, GamePhase};
use crate::maps::{Grid, MapId, PopEffect};
use crate::rng::Rng;
use crate::sprites::SpriteAtlas;

pub fn render_game(canvas: &HtmlCanvasElement, game: &Game, atlas: &SpriteAtlas) {
    let Ok(Some(ctx_obj)) = canvas.get_context("2d") else { return };
    let ctx: CanvasRenderingContext2d = ctx_obj.dyn_into().unwrap();
    ctx.set_image_smoothing_enabled(false);

    let w = canvas.width() as f64;
    let h = canvas.height() as f64;
    let ts = w / (GRID_W as f64);

    // Subtle impact screen-shake on big lightning blasts (keeps HUD steady outside save/restore)
    ctx.save();
    if game.shake_timer > 0.0 && !game.paused && !game.is_preview_demo {
        let amp = game.shake_intensity * (game.shake_timer / 0.16).min(1.0);
        let ox = ((game.elapsed * 97.0).sin() * amp).round();
        let oy = ((game.elapsed * 131.0).cos() * amp).round();
        ctx.set_fill_style_str("#000000");
        ctx.fill_rect(0.0, 0.0, w, h);
        let _ = ctx.translate(ox, oy);
    }

    // 1. Authentic 13x11 tile layer (sand, sand-under-wall 3D shadow, sand-under-block 3D shadow, walls, blocks)
    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let t = game.grid.tiles[y][x];
            let sprite = match t {
                Tile::Wall => &atlas.wall_tile,
                Tile::Block => &atlas.block_tile,
                Tile::Floor => {
                    if y > 0 {
                        match game.grid.tiles[y - 1][x] {
                            Tile::Wall => &atlas.sand_under_wall,
                            Tile::Block => &atlas.sand_under_block,
                            Tile::Floor => &atlas.sand_tile,
                        }
                    } else {
                        &atlas.sand_tile
                    }
                }
            };
            let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                sprite,
                (x as f64) * ts,
                (y as f64) * ts,
                ts,
                ts,
            );
        }
    }

    // 2. Sudden death edge pulse
    if game.sudden_death_active {
        let pulse = 0.14 + (game.elapsed * 8.0).sin() * 0.08;
        ctx.set_fill_style_str(&format!("rgba(255, 60, 20, {pulse:.3})"));
        ctx.fill_rect(0.0, 0.0, w, ts * 0.22);
        ctx.fill_rect(0.0, h - ts * 0.22, w, ts * 0.22);
    }

    // 3. Persistent charred elimination craters & active 5-frame death crumble animations
    for p in &game.players {
        if !p.alive {
            if let Some((dx, dy)) = p.death_pos {
                if let Some(set) = atlas.get_robot_set(p.suit.primary) {
                    let sp = &set.death[p.death_frame()];
                    draw_tall_robot_sprite(&ctx, sp, dx, dy, ts);
                }
            }
        }
    }

    // 4. Popping blue block bubbles + sparkle bursts
    for pop in &game.grid.pop_effects {
        draw_block_pop(&ctx, pop, ts, atlas);
    }

    // 5. Animated power-up tiles (3 sparkle frames)
    for pu in &game.powerups {
        draw_powerup(&ctx, pu, ts, atlas);
    }

    // 6. Animated Tesla bombs (3 blink frames)
    for bomb in &game.bombs {
        draw_bomb(&ctx, bomb, ts, atlas);
    }

    // 7. Living robots depth-sorted by fine Y
    let mut alive_players: Vec<&Player> = game.players.iter().filter(|p| p.alive).collect();
    alive_players.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal));
    for p in &alive_players {
        let is_winner = game.phase == GamePhase::Finished && game.winner_id == Some(p.id);
        draw_robot(&ctx, p, ts, game.elapsed, is_winner, atlas);
    }

    // 7b. Classic half-tile block walk desync: show faint phantom where other players / bots see you walking
    if !game.is_preview_demo {
        for p in &alive_players {
            if p.desync_active && (p.remote_x - p.x).hypot(p.remote_y - p.y) > 0.22 {
                if let Some(set) = atlas.get_robot_set(p.suit.primary) {
                    let sp = set.walk_frame(p.desync_dir, p.walk_frame());
                    ctx.save();
                    ctx.set_global_alpha(0.36);
                    draw_tall_robot_sprite(&ctx, sp, p.remote_x, p.remote_y, ts);
                    ctx.restore();
                }
            }
        }
    }

    // 8. Authentic electric lightning blast sprites (center cross + directional beams)
    for ex in &game.explosions {
        draw_explosion(&ctx, ex, ts, game.elapsed, atlas);
    }

    // 9. Crisp electric spark particles
    if !game.sparks.is_empty() {
        ctx.save();
        for s in &game.sparks {
            let a = (s.life / s.max_life).max(0.0);
            ctx.set_global_alpha(a);
            ctx.set_fill_style_str(if s.white { "#ffffff" } else { "#35c8ff" });
            let sz = (s.size * (ts / 55.0)).max(2.0);
            ctx.fill_rect(s.x * ts - sz / 2.0, s.y * ts - sz / 2.0, sz, sz);
        }
        ctx.restore();
    }

    // End world shake transform before drawing steady HUD overlays
    ctx.restore();

    if game.is_preview_demo {
        return;
    }

    // 10. Start-of-match nameplates ('you' in yellow, bots in white)
    if game.nameplate_timer > 0.0 {
        let alpha = (game.nameplate_timer / 0.5).min(1.0);
        draw_nameplates(&ctx, game, ts, w, h, alpha);
    }

    // 10b. Comic speech bubbles above talking robots (homage to original Java applet!)
    draw_speech_bubbles(&ctx, game, ts, w);

    // 10c. Subtle fading in-arena chat/elimination feed (bottom-left)
    draw_arena_feed(&ctx, game, ts, h);

    // 10d. Authentic bottom-center chat prompt matching original Java Applet screenshot
    if !game.chat_typing && !game.paused {
        draw_chat_hint(&ctx, w, h, ts);
    }

    // 11. Top-left glossy 3D floating red hearts (with authentic 3-frame shrink pop on damage)
    if let Some(p1) = game.primary_human() {
        draw_hud_hearts(&ctx, p1.lives, p1.heart_pop_timer, ts, atlas);
    }

    // 12. Top-right bold outlined countdown timer
    draw_hud_timer(&ctx, game.time_remaining, game.sudden_death_active, w, ts);

    // 13. Center overlays (PAUSED, 3..2..1..GO!, and Victory banner)
    if game.paused {
        ctx.save();
        ctx.set_fill_style_str("rgba(10, 14, 18, 0.45)");
        ctx.fill_rect(0.0, 0.0, w, h);
        ctx.restore();
        draw_center_banner(&ctx, "PAUSED", Some("Press P or ESC to resume"), w, h, ts, false);
    } else if game.phase == GamePhase::Countdown {
        let num = (game.countdown_timer.ceil() as i32).max(1);
        draw_center_banner(&ctx, &num.to_string(), Some("get ready!"), w, h, ts, true);
    } else if game.go_timer > 0.0 {
        draw_center_banner(&ctx, "GO!", None, w, h, ts, true);
    } else if game.phase == GamePhase::Finished {
        let sec = (game.return_timer.ceil() as i32).max(0);
        let sub = if game.auto_return_lobby {
            format!("returning to lobby in {sec} second{}", if sec == 1 { "" } else { "s" })
        } else {
            "click Rematch to play again".to_string()
        };
        draw_center_banner(&ctx, &game.winner_message, Some(&sub), w, h, ts, false);
    }
}

pub fn render_map_preview(canvas: &HtmlCanvasElement, map_id: MapId, atlas: &SpriteAtlas) {
    let Ok(Some(ctx_obj)) = canvas.get_context("2d") else { return };
    let ctx: CanvasRenderingContext2d = ctx_obj.dyn_into().unwrap();
    ctx.set_image_smoothing_enabled(false);

    let mut rng = Rng::from_seed(map_id.preview_seed());
    let grid = Grid::generate(map_id, &mut rng);
    let presets = map_id.preset_powerups();

    let cell_w = (canvas.width() as f64) / (GRID_W as f64);
    let cell_h = (canvas.height() as f64) / (GRID_H as f64);

    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let t = grid.tiles[y][x];
            let sprite = match t {
                Tile::Wall => &atlas.wall_tile,
                Tile::Block => &atlas.block_tile,
                Tile::Floor => {
                    if y > 0 {
                        match grid.tiles[y - 1][x] {
                            Tile::Wall => &atlas.sand_under_wall,
                            Tile::Block => &atlas.sand_under_block,
                            Tile::Floor => &atlas.sand_tile,
                        }
                    } else {
                        &atlas.sand_tile
                    }
                }
            };
            let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                sprite,
                (x as f64) * cell_w,
                (y as f64) * cell_h,
                cell_w,
                cell_h,
            );
        }
    }

    for &(px, py, _) in &presets {
        let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            &atlas.heart_hud,
            (px as f64) * cell_w + cell_w * 0.14,
            (py as f64) * cell_h + cell_h * 0.16,
            cell_w * 0.72,
            cell_h * 0.66,
        );
    }
}

fn draw_block_pop(ctx: &CanvasRenderingContext2d, pop: &PopEffect, ts: f64, atlas: &SpriteAtlas) {
    let progress = (1.0 - pop.timer / pop.duration).clamp(0.0, 0.999);
    let bubble_idx = ((progress * 3.0) as usize).min(2);
    let sparkle_idx = ((progress * 6.0) as usize).min(5);
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
        &atlas.pop_bubbles[bubble_idx],
        (pop.x as f64) * ts,
        (pop.y as f64) * ts,
        ts,
        ts,
    );
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
        &atlas.sparkles[sparkle_idx],
        (pop.x as f64) * ts,
        (pop.y as f64) * ts,
        ts,
        ts,
    );
}

fn draw_powerup(ctx: &CanvasRenderingContext2d, pu: &PowerUp, ts: f64, atlas: &SpriteAtlas) {
    let sprite = atlas.powerup_sprite(pu.kind, pu.anim_frame());
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
        sprite,
        (pu.x as f64) * ts,
        (pu.y as f64) * ts,
        ts,
        ts * (32.0 / 33.0),
    );
}

fn draw_bomb(ctx: &CanvasRenderingContext2d, bomb: &Bomb, ts: f64, atlas: &SpriteAtlas) {
    let sprite = &atlas.bomb_frames[bomb.sprite_index()];
    let scale = bomb.scale();
    let dw = ts * scale;
    let dh = ts * scale;
    let ox = (bomb.x as f64) * ts - (dw - ts) / 2.0;
    let oy = (bomb.y as f64) * ts - (dh - ts) / 2.0;
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(sprite, ox, oy, dw, dh);
}

fn draw_tall_robot_sprite(
    ctx: &CanvasRenderingContext2d,
    sprite: &HtmlCanvasElement,
    gx: f64,
    gy: f64,
    ts: f64,
) {
    let scale = ts / (SPRITE_PX as f64);
    let dw = (sprite.width() as f64) * scale;
    let dh = (sprite.height() as f64) * scale;
    // Center horizontally in tile; align boots cleanly near bottom of tile while dome rises into tile above
    let px = gx * ts + (ts - dw) * 0.5;
    let py = gy * ts + ts - dh + ts * 0.04;
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(sprite, px, py, dw, dh);
}

fn draw_robot(
    ctx: &CanvasRenderingContext2d,
    player: &Player,
    ts: f64,
    elapsed: f64,
    is_winner: bool,
    atlas: &SpriteAtlas,
) {
    let Some(set) = atlas.get_robot_set(player.suit.primary) else {
        return;
    };

    let sprite = if is_winner {
        // Authentic 3-frame cheering victory dance!
        let f = ((elapsed * 7.0) as usize) % 3;
        &set.victory[f]
    } else if player.hurt_flash > 0.0 {
        // Authentic 2-frame electrocuted cyan-outline zap animation!
        let f = ((elapsed * 18.0) as usize) % 2;
        &set.zap[f]
    } else {
        set.walk_frame(player.direction, player.walk_frame())
    };

    ctx.save();
    if player.is_blink_dim() {
        ctx.set_global_alpha(0.38);
    }
    draw_tall_robot_sprite(ctx, sprite, player.x, player.y, ts);
    ctx.restore();
}

fn draw_explosion(
    ctx: &CanvasRenderingContext2d,
    ex: &Explosion,
    ts: f64,
    elapsed: f64,
    atlas: &SpriteAtlas,
) {
    let progress = ex.progress();
    let alpha = if progress < 0.75 {
        1.0
    } else {
        (1.0 - (progress - 0.75) / 0.25).max(0.0)
    };
    let anim = ((elapsed * 18.0) as usize + ex.seed as usize) % 4;

    ctx.save();
    ctx.set_global_alpha(alpha);

    // Draw directional lightning rays using exact 90-degree rotations synchronized to blast_center[anim]:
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
                &atlas.beam_tip[dir_idx][anim]
            } else {
                &atlas.beam_mid[dir_idx][anim]
            };
            let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                sprite,
                tx * ts,
                ty * ts,
                ts,
                ts,
            );
        }
    }

    // Center electric cross flash (same frame `anim` so all 4 arms join pixel-for-pixel!)
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
        &atlas.blast_center[anim],
        (ex.x as f64) * ts,
        (ex.y as f64) * ts,
        ts,
        ts,
    );

    ctx.restore();
}

fn draw_nameplates(
    ctx: &CanvasRenderingContext2d,
    game: &Game,
    ts: f64,
    canvas_w: f64,
    canvas_h: f64,
    alpha: f64,
) {
    ctx.save();
    ctx.set_global_alpha(alpha);
    ctx.set_font(&format!("bold {}px Verdana, Arial, sans-serif", (ts * 0.25).round() as i32));
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");

    for p in &game.players {
        if !p.alive {
            continue;
        }
        let label = match p.local_player_index {
            Some(0) => "you",
            Some(1) => "P2",
            _ => p.name.as_str(),
        };
        let text_w = ctx.measure_text(label).map(|m| m.width()).unwrap_or(50.0);
        let box_w = text_w + 16.0;
        let box_h = (ts * 0.42).round();

        let mut cx = (p.x + 0.5) * ts;
        let mut cy = if p.y < 2.0 {
            (p.y + 1.38) * ts
        } else if (4.0..=7.0).contains(&p.y) {
            (p.y + 1.28) * ts
        } else {
            (p.y - 0.35) * ts
        };

        cx = cx.clamp(box_w / 2.0 + 6.0, canvas_w - box_w / 2.0 - 6.0);
        cy = cy.clamp(box_h / 2.0 + 6.0, canvas_h - box_h / 2.0 - 6.0);

        let bg = match p.local_player_index {
            Some(0) => "#f6e179",
            Some(1) => "#b6f2c2",
            _ => "#ffffff",
        };
        ctx.set_fill_style_str(bg);
        ctx.set_stroke_style_str("#222222");
        ctx.set_line_width(1.5);
        round_rect(ctx, cx - box_w / 2.0, cy - box_h / 2.0, box_w, box_h, 4.0);
        ctx.fill();
        ctx.stroke();

        ctx.set_fill_style_str("#111111");
        let _ = ctx.fill_text(label, cx, cy + 0.5);
    }
    ctx.restore();
}

fn draw_hud_hearts(
    ctx: &CanvasRenderingContext2d,
    lives: u8,
    heart_pop_timer: f64,
    ts: f64,
    atlas: &SpriteAtlas,
) {
    let scale = ts / (SPRITE_PX as f64);
    let hw = (atlas.heart_hud.width() as f64) * scale;
    let hh = (atlas.heart_hud.height() as f64) * scale;
    let gap = (ts * 0.10).round();
    let sx = (ts * 0.20).round();
    let sy = (ts * 0.20).round();
    for i in 0..lives {
        let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            &atlas.heart_hud,
            sx + (i as f64) * (hw + gap),
            sy,
            hw,
            hh,
        );
    }
    // Authentic 3-size shrinking pop animation using graphics.gif's large/medium/small heart sprites
    if heart_pop_timer > 0.0 {
        let sprite = if heart_pop_timer > 0.28 {
            &atlas.heart_hud
        } else if heart_pop_timer > 0.14 {
            &atlas.heart_hud_med
        } else {
            &atlas.heart_hud_small
        };
        let pw = (sprite.width() as f64) * scale;
        let ph = (sprite.height() as f64) * scale;
        let slot_x = sx + (lives as f64) * (hw + gap) + (hw - pw) * 0.5;
        let slot_y = sy + (hh - ph) * 0.5;
        let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(sprite, slot_x, slot_y, pw, ph);
    }
}

fn draw_hud_timer(
    ctx: &CanvasRenderingContext2d,
    seconds: f64,
    sudden_death: bool,
    canvas_w: f64,
    ts: f64,
) {
    let s = (seconds.ceil() as i32).max(0);
    let text = format!("{}:{:02}", s / 60, s % 60);
    ctx.save();
    ctx.set_font(&format!("900 {}px Verdana, Arial, sans-serif", (ts * 0.52).round() as i32));
    ctx.set_text_align("right");
    ctx.set_text_baseline("top");
    ctx.set_line_join("round");
    ctx.set_line_width(6.0);
    ctx.set_stroke_style_str("#000000");

    let x = canvas_w - (ts * 0.22).round();
    let y = (ts * 0.16).round();
    let _ = ctx.stroke_text(&text, x, y);
    let flash = sudden_death && ((seconds * 4.0) as i32) % 2 == 0;
    ctx.set_fill_style_str(if flash { "#ff6448" } else { "#ffffff" });
    let _ = ctx.fill_text(&text, x, y);
    ctx.restore();
}

fn draw_center_banner(
    ctx: &CanvasRenderingContext2d,
    main_text: &str,
    sub_text: Option<&str>,
    w: f64,
    h: f64,
    ts: f64,
    big: bool,
) {
    ctx.save();
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    ctx.set_line_join("round");

    let main_sz = (ts * if big { 1.38 } else { 0.86 }).round() as i32;
    ctx.set_font(&format!("900 {main_sz}px Verdana, Arial, sans-serif"));
    ctx.set_line_width(if big { 10.0 } else { 8.0 });
    ctx.set_stroke_style_str("#000000");
    let main_y = h / 2.0 - if sub_text.is_some() { ts * 0.18 } else { 0.0 };
    let _ = ctx.stroke_text(main_text, w / 2.0, main_y);
    ctx.set_fill_style_str("#ffffff");
    let _ = ctx.fill_text(main_text, w / 2.0, main_y);

    if let Some(sub) = sub_text {
        let sub_sz = (ts * 0.34).round() as i32;
        ctx.set_font(&format!("bold {sub_sz}px Verdana, Arial, sans-serif"));
        ctx.set_line_width(5.0);
        ctx.set_stroke_style_str("#000000");
        let _ = ctx.stroke_text(sub, w / 2.0, h / 2.0 + ts * 0.52);
        ctx.set_fill_style_str("#ffffff");
        let _ = ctx.fill_text(sub, w / 2.0, h / 2.0 + ts * 0.52);
    }

    ctx.restore();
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
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    tail_x: f64,
    tail_up: bool,
) {
    let tx = tail_x.clamp(x + r + 5.0, x + w - r - 5.0);
    ctx.begin_path();
    ctx.move_to(x + r, y);
    if tail_up {
        ctx.line_to(tx - 4.0, y);
        ctx.line_to(tx, y - 7.0);
        ctx.line_to(tx + 4.0, y);
    }
    ctx.line_to(x + w - r, y);
    let _ = ctx.quadratic_curve_to(x + w, y, x + w, y + r);
    ctx.line_to(x + w, y + h - r);
    let _ = ctx.quadratic_curve_to(x + w, y + h, x + w - r, y + h);
    if !tail_up {
        ctx.line_to(tx + 4.0, y + h);
        ctx.line_to(tx, y + h + 7.0);
        ctx.line_to(tx - 4.0, y + h);
    }
    ctx.line_to(x + r, y + h);
    let _ = ctx.quadratic_curve_to(x, y + h, x, y + h - r);
    ctx.line_to(x, y + r);
    let _ = ctx.quadratic_curve_to(x, y, x + r, y);
    ctx.close_path();
}

fn draw_speech_bubbles(ctx: &CanvasRenderingContext2d, game: &Game, ts: f64, canvas_w: f64) {
    ctx.save();
    let font_px = (ts * 0.23).round() as i32;
    ctx.set_font(&format!("bold {font_px}px Verdana, Arial, sans-serif"));
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");

    for p in &game.players {
        let Some(ref text) = p.speech_text else {
            continue;
        };
        let alpha = (p.speech_timer / 0.5).min(1.0);
        ctx.set_global_alpha(alpha);

        let lines = wrap_bubble_lines(text, 22);
        let max_line_w = lines
            .iter()
            .map(|l| ctx.measure_text(l).map(|m| m.width()).unwrap_or(40.0))
            .fold(0.0_f64, f64::max);
        let line_h = (font_px as f64) + 3.0;
        let box_w = (max_line_w + 18.0).max(38.0);
        let box_h = (lines.len() as f64 * line_h + 10.0).max((ts * 0.44).round());

        let rx = (p.x + 0.5) * ts;
        let tail_up = p.y < 1.3;
        let ry = if tail_up {
            (p.y + 1.24) * ts + box_h * 0.5
        } else {
            (p.y - 0.34) * ts - box_h * 0.5
        };
        let cx = rx.clamp(box_w / 2.0 + 6.0, canvas_w - box_w / 2.0 - 6.0);

        ctx.set_fill_style_str("#ffffff");
        ctx.set_stroke_style_str("#111111");
        ctx.set_line_width(2.0);
        draw_speech_bubble_path(
            ctx,
            cx - box_w / 2.0,
            ry - box_h / 2.0,
            box_w,
            box_h,
            6.0,
            rx,
            tail_up,
        );
        ctx.fill();
        ctx.stroke();

        ctx.set_fill_style_str("#000000");
        let start_y = ry - ((lines.len() as f64 - 1.0) * line_h) * 0.5 + 0.5;
        for (idx, line) in lines.iter().enumerate() {
            let _ = ctx.fill_text(line, cx, start_y + (idx as f64) * line_h);
        }
    }
    ctx.restore();
}

fn draw_arena_feed(ctx: &CanvasRenderingContext2d, game: &Game, ts: f64, canvas_h: f64) {
    if game.arena_feed.is_empty() {
        return;
    }
    ctx.save();
    let font_px = (ts * 0.22).round() as i32;
    ctx.set_font(&format!("bold {font_px}px Verdana, Arial, sans-serif"));
    ctx.set_text_align("left");
    ctx.set_text_baseline("bottom");
    ctx.set_line_join("round");
    ctx.set_line_width(3.0);

    let line_h = (ts * 0.30).round();
    let base_y = canvas_h - (ts * 0.56);
    let total = game.arena_feed.len();
    for (idx, (msg, timer)) in game.arena_feed.iter().enumerate() {
        let alpha = (*timer / 0.9).min(1.0);
        ctx.set_global_alpha(alpha);
        let y = base_y - ((total - 1 - idx) as f64) * line_h;
        ctx.set_stroke_style_str("#000000");
        let _ = ctx.stroke_text(msg, 10.0, y);
        ctx.set_fill_style_str("#fff7c2");
        let _ = ctx.fill_text(msg, 10.0, y);
    }
    ctx.restore();
}

fn draw_chat_hint(ctx: &CanvasRenderingContext2d, canvas_w: f64, canvas_h: f64, ts: f64) {
    let text = "Type on your keyboard and press ENTER to chat";
    ctx.save();
    let font_px = (ts * 0.22).round() as i32;
    ctx.set_font(&format!("bold {font_px}px Verdana, Arial, sans-serif"));
    ctx.set_text_align("center");
    ctx.set_text_baseline("bottom");
    ctx.set_line_join("round");
    ctx.set_line_width(3.5);
    ctx.set_stroke_style_str("#000000");
    let y = canvas_h - 8.0;
    let _ = ctx.stroke_text(text, canvas_w / 2.0, y);
    ctx.set_fill_style_str("#ffffff");
    let _ = ctx.fill_text(text, canvas_w / 2.0, y);
    ctx.restore();
}

fn round_rect(ctx: &CanvasRenderingContext2d, x: f64, y: f64, w: f64, h: f64, r: f64) {
    ctx.begin_path();
    ctx.move_to(x + r, y);
    ctx.line_to(x + w - r, y);
    let _ = ctx.quadratic_curve_to(x + w, y, x + w, y + r);
    ctx.line_to(x + w, y + h - r);
    let _ = ctx.quadratic_curve_to(x + w, y + h, x + w - r, y + h);
    ctx.line_to(x + r, y + h);
    let _ = ctx.quadratic_curve_to(x, y + h, x, y + h - r);
    ctx.line_to(x, y + r);
    let _ = ctx.quadratic_curve_to(x, y, x + r, y);
    ctx.close_path();
}
