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
    let overhang = (4.0 / (SPRITE_PX as f64)) * ts;

    // 1. Mottled sand floor
    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let v = (x * 7 + y * 13) & 3;
            let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                &atlas.floor_variants[v],
                (x as f64) * ts,
                (y as f64) * ts,
                ts,
                ts,
            );
        }
    }

    // 2. Sudden death pulse edge glow
    if game.sudden_death_active {
        let pulse = 0.14 + (game.elapsed * 8.0).sin() * 0.08;
        ctx.set_fill_style_str(&format!("rgba(255, 60, 20, {pulse:.3})"));
        ctx.fill_rect(0.0, 0.0, w, ts * 0.25);
        ctx.fill_rect(0.0, h - ts * 0.25, w, ts * 0.25);
    }

    // 3. Persistent charred elimination craters
    for p in &game.players {
        if !p.alive {
            if let Some((dx, dy)) = p.death_pos {
                let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    &atlas.death_crater,
                    dx * ts,
                    dy * ts,
                    ts,
                    ts,
                );
            }
        }
    }

    // 4. Row-by-row 2.5D depth-sorted pass
    for row in 0..GRID_H {
        let row_i = row as i32;

        // 4a. Walls & blue blocks with 2.5D drop shadows
        for x in 0..GRID_W {
            let t = game.grid.tiles[row][x];
            if t == Tile::Wall || t == Tile::Block {
                if row + 1 < GRID_H && game.grid.tiles[row + 1][x] == Tile::Floor {
                    ctx.set_fill_style_str("rgba(20, 12, 4, 0.25)");
                    ctx.fill_rect(
                        (x as f64) * ts + 1.0,
                        ((row + 1) as f64) * ts,
                        ts - 1.0,
                        overhang + 3.0,
                    );
                }
                let sprite = if t == Tile::Wall {
                    &atlas.wall_tile
                } else {
                    &atlas.block_tile
                };
                let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    sprite,
                    (x as f64) * ts,
                    (row as f64) * ts,
                    ts,
                    ts + overhang,
                );
            }
        }

        // 4b. Popping blue energy bubbles
        for pop in &game.grid.pop_effects {
            if pop.y == row_i {
                draw_block_pop(&ctx, pop, ts);
            }
        }

        // 4c. Power-ups
        for pu in &game.powerups {
            if pu.y == row_i {
                draw_powerup(&ctx, pu, ts, atlas);
            }
        }

        // 4d. Bombs
        for bomb in &game.bombs {
            if bomb.y == row_i {
                draw_bomb(&ctx, bomb, ts, atlas);
            }
        }

        // 4e. Living robots in this row sorted by fine Y
        let mut row_players: Vec<&Player> = game
            .players
            .iter()
            .filter(|p| p.alive && p.tile_y() == row_i)
            .collect();
        row_players.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal));
        for p in row_players {
            draw_robot(&ctx, p, ts, atlas);
        }
    }

    // 5. Electric lightning blasts
    for ex in &game.explosions {
        draw_explosion(&ctx, ex, ts, game.elapsed);
    }

    // 6. Electric spark particles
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

    if game.is_preview_demo {
        return;
    }

    // 7. Start-of-match player nameplates
    if game.nameplate_timer > 0.0 {
        let alpha = (game.nameplate_timer / 0.5).min(1.0);
        draw_nameplates(&ctx, game, ts, w, h, alpha);
    }

    // 8. Top-left floating red hearts for primary human player
    if let Some(p1) = game.primary_human() {
        draw_hud_hearts(&ctx, p1.lives, ts, atlas);
    }

    // 9. Top-right bold outlined 4:00 countdown timer
    draw_hud_timer(&ctx, game.time_remaining, game.sudden_death_active, w, ts);

    // 10. Center overlays (3..2..1..GO! & Victory)
    if game.phase == GamePhase::Countdown {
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
    let overhang = (4.0 / (SPRITE_PX as f64)) * cell_h;

    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let v = (x * 7 + y * 13) & 3;
            let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                &atlas.floor_variants[v],
                (x as f64) * cell_w,
                (y as f64) * cell_h,
                cell_w,
                cell_h,
            );
        }
    }

    for y in 0..GRID_H {
        for x in 0..GRID_W {
            let t = grid.tiles[y][x];
            if t == Tile::Wall || t == Tile::Block {
                if y + 1 < GRID_H && grid.tiles[y + 1][x] == Tile::Floor {
                    ctx.set_fill_style_str("rgba(0,0,0,0.22)");
                    ctx.fill_rect((x as f64) * cell_w, ((y + 1) as f64) * cell_h, cell_w, overhang + 2.0);
                }
                let sprite = if t == Tile::Wall { &atlas.wall_tile } else { &atlas.block_tile };
                let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    sprite,
                    (x as f64) * cell_w,
                    (y as f64) * cell_h,
                    cell_w,
                    cell_h + overhang,
                );
            }
        }
        for &(px, py, _) in &presets {
            if py == y as i32 {
                let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    &atlas.heart_hud,
                    (px as f64) * cell_w + cell_w * 0.12,
                    (py as f64) * cell_h + cell_h * 0.14,
                    cell_w * 0.76,
                    cell_h * 0.72,
                );
            }
        }
    }
}

fn draw_block_pop(ctx: &CanvasRenderingContext2d, pop: &PopEffect, ts: f64) {
    let progress = 1.0 - pop.timer / pop.duration;
    let cx = (pop.x as f64 + 0.5) * ts;
    let cy = (pop.y as f64 + 0.5) * ts;
    let radius = (ts * (0.42 * (1.0 - progress * 0.45))).max(2.0);
    let alpha = (1.0 - progress).max(0.0);

    ctx.save();
    ctx.set_global_alpha(alpha);
    if let Ok(grad) = ctx.create_radial_gradient(
        cx - radius * 0.3,
        cy - radius * 0.3,
        radius * 0.1,
        cx,
        cy,
        radius,
    ) {
        let _ = grad.add_color_stop(0.0, "#c8f5ff");
        let _ = grad.add_color_stop(0.55, "#1995e3");
        let _ = grad.add_color_stop(1.0, "#095fa6");
        ctx.set_fill_style_canvas_gradient(&grad);
    } else {
        ctx.set_fill_style_str("#1995e3");
    }
    ctx.begin_path();
    let _ = ctx.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
    ctx.fill();
    ctx.set_stroke_style_str("#9be8ff");
    ctx.set_line_width(2.0);
    ctx.stroke();
    ctx.restore();
}

fn draw_powerup(ctx: &CanvasRenderingContext2d, pu: &PowerUp, ts: f64, atlas: &SpriteAtlas) {
    let pulse = (pu.age * 5.5).sin() * 1.4;
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
        atlas.powerup_sprite(pu.kind),
        (pu.x as f64) * ts,
        (pu.y as f64) * ts + pulse,
        ts,
        ts,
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

fn draw_robot(ctx: &CanvasRenderingContext2d, player: &Player, ts: f64, atlas: &SpriteAtlas) {
    let sprite = atlas.robot_sprite(player.palette.id, player.direction, player.walk_frame());
    let dw = ts;
    let dh = (40.0 / (SPRITE_PX as f64)) * ts;
    let px = player.x * ts;
    let py = player.y * ts - (dh - ts) + ts * 0.04;

    ctx.save();
    if player.is_blink_dim() {
        ctx.set_global_alpha(0.35);
    }
    if player.hurt_flash > 0.0 {
        ctx.set_filter("brightness(1.9) saturate(1.4)");
    }
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(sprite, px, py, dw, dh);
    ctx.restore();
}

fn draw_explosion(ctx: &CanvasRenderingContext2d, ex: &Explosion, ts: f64, elapsed: f64) {
    let progress = ex.progress();
    let alpha = if progress < 0.72 {
        1.0
    } else {
        (1.0 - (progress - 0.72) / 0.28).max(0.0)
    };
    let flicker = (elapsed * 26.0) as i32 + (ex.seed as i32);

    ctx.save();
    ctx.set_global_alpha(alpha);
    ctx.set_line_cap("round");
    ctx.set_line_join("round");

    let cx = (ex.x as f64 + 0.5) * ts;
    let cy = (ex.y as f64 + 0.5) * ts;

    for ray in &ex.rays {
        let end_x = ((ex.x + ray.dx * ray.length) as f64 + 0.5) * ts;
        let end_y = ((ex.y + ray.dy * ray.length) as f64 + 0.5) * ts;
        let segments = (ray.length * 4).max(4);

        let build_pts = |amp: f64, salt: f64| -> Vec<(f64, f64)> {
            let mut pts = Vec::with_capacity((segments + 1) as usize);
            pts.push((cx, cy));
            for i in 1..segments {
                let t = (i as f64) / (segments as f64);
                let bx = cx + (end_x - cx) * t;
                let by = cy + (end_y - cy) * t;
                let h = ((i as f64) * 19.7 + (flicker as f64) * 3.1 + salt * 7.3).sin();
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                let jitter = sign * (0.45 + h.abs() * 0.55) * amp;
                if ray.vertical {
                    pts.push((bx + jitter, by));
                } else {
                    pts.push((bx, by + jitter));
                }
            }
            pts.push((end_x, end_y));
            pts
        };

        let main_pts = build_pts(ts * 0.24, 1.0);
        let branch_pts = build_pts(ts * 0.28, 2.0);

        stroke_path(ctx, &main_pts, "#0a7cff", ts * 0.28);
        stroke_path(ctx, &branch_pts, "#12a4ff", ts * 0.16);
        stroke_path(ctx, &main_pts, "#47d4ff", ts * 0.17);
        stroke_path(ctx, &main_pts, "#ffffff", ts * 0.085);
        stroke_path(ctx, &branch_pts, "#e8fbff", ts * 0.055);
    }

    let core_r = ts * (0.42 - progress * 0.14);
    ctx.set_fill_style_str("#189cff");
    draw_star(ctx, cx, cy, 8, core_r * 1.15, core_r * 0.52, (flicker as f64) * 0.35);
    ctx.fill();

    ctx.set_fill_style_str("#ffffff");
    draw_star(ctx, cx, cy, 8, core_r * 0.78, core_r * 0.34, (flicker as f64) * 0.35);
    ctx.fill();

    ctx.restore();
}

fn stroke_path(ctx: &CanvasRenderingContext2d, pts: &[(f64, f64)], color: &str, width: f64) {
    ctx.set_stroke_style_str(color);
    ctx.set_line_width(width.max(1.5));
    ctx.begin_path();
    ctx.move_to(pts[0].0, pts[0].1);
    for &(x, y) in &pts[1..] {
        ctx.line_to(x, y);
    }
    ctx.stroke();
}

fn draw_star(
    ctx: &CanvasRenderingContext2d,
    cx: f64,
    cy: f64,
    spikes: usize,
    outer_r: f64,
    inner_r: f64,
    rot: f64,
) {
    ctx.begin_path();
    for i in 0..(spikes * 2) {
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        let a = (i as f64) * std::f64::consts::PI / (spikes as f64) + rot;
        let x = cx + a.cos() * r;
        let y = cy + a.sin() * r;
        if i == 0 {
            ctx.move_to(x, y);
        } else {
            ctx.line_to(x, y);
        }
    }
    ctx.close_path();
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

fn draw_hud_hearts(ctx: &CanvasRenderingContext2d, lives: u8, ts: f64, atlas: &SpriteAtlas) {
    let hw = (ts * 0.6).round();
    let hh = (ts * 0.52).round();
    let gap = (ts * 0.08).round();
    let sx = (ts * 0.22).round();
    let sy = (ts * 0.22).round();
    for i in 0..lives {
        let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            &atlas.heart_hud,
            sx + (i as f64) * (hw + gap),
            sy,
            hw,
            hh,
        );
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
