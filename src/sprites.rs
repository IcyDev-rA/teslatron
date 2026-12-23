use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Document, HtmlCanvasElement};

use crate::config::{
    palette_index, AvatarRecipe, Direction, Palette, PowerUpType, PLAYER_PALETTES, SPRITE_PX,
};
use crate::rng::hash2d;

fn make_canvas(doc: &Document, w: u32, h: u32) -> (HtmlCanvasElement, CanvasRenderingContext2d) {
    let canvas: HtmlCanvasElement = doc
        .create_element("canvas")
        .unwrap()
        .dyn_into()
        .unwrap();
    canvas.set_width(w);
    canvas.set_height(h);
    let ctx: CanvasRenderingContext2d = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    ctx.set_image_smoothing_enabled(false);
    (canvas, ctx)
}

#[inline]
fn px(ctx: &CanvasRenderingContext2d, x: i32, y: i32, w: i32, h: i32, color: &str) {
    ctx.set_fill_style_str(color);
    ctx.fill_rect(x as f64, y as f64, w as f64, h as f64);
}

pub struct SpriteAtlas {
    pub floor_variants: [HtmlCanvasElement; 4],
    pub wall_tile: HtmlCanvasElement,
    pub block_tile: HtmlCanvasElement,
    pub bomb_frames: [HtmlCanvasElement; 3],
    pub pu_bomb: HtmlCanvasElement,
    pub pu_lightning: HtmlCanvasElement,
    pub pu_boot: HtmlCanvasElement,
    pub pu_heart: HtmlCanvasElement,
    /// robots[palette_idx][dir_idx][walk_frame]
    pub robots: [[[HtmlCanvasElement; 3]; 4]; 5],
    pub death_crater: HtmlCanvasElement,
    pub heart_hud: HtmlCanvasElement,
    pub mini_bomb: HtmlCanvasElement,
    pub mini_lightning: HtmlCanvasElement,
    pub mini_heart: HtmlCanvasElement,
    pub open_seat_avatar: HtmlCanvasElement,
}

impl SpriteAtlas {
    pub fn build(doc: &Document) -> Self {
        let floor_variants = [
            build_sand_tile(doc, 0),
            build_sand_tile(doc, 1),
            build_sand_tile(doc, 2),
            build_sand_tile(doc, 3),
        ];
        let wall_tile = build_wall_tile(doc);
        let block_tile = build_block_tile(doc);
        let bomb_frames = [
            build_bomb_sprite(doc, false, false),
            build_bomb_sprite(doc, true, false),
            build_bomb_sprite(doc, true, true),
        ];

        let pu_bomb = build_powerup_tile(doc, PowerUpType::Bomb);
        let pu_lightning = build_powerup_tile(doc, PowerUpType::Lightning);
        let pu_boot = build_powerup_tile(doc, PowerUpType::Boot);
        let pu_heart = build_powerup_tile(doc, PowerUpType::Heart);

        let dirs = [Direction::Down, Direction::Up, Direction::Left, Direction::Right];
        let robots = std::array::from_fn(|p_idx| {
            let pal = PLAYER_PALETTES[p_idx];
            std::array::from_fn(|d_idx| {
                let dir = dirs[d_idx];
                std::array::from_fn(|f| build_robot_sprite(doc, pal, dir, f))
            })
        });

        Self {
            floor_variants,
            wall_tile,
            block_tile,
            bomb_frames,
            pu_bomb,
            pu_lightning,
            pu_boot,
            pu_heart,
            robots,
            death_crater: build_death_crater(doc),
            heart_hud: build_heart_hud(doc),
            mini_bomb: build_mini_icon(doc, "bomb"),
            mini_lightning: build_mini_icon(doc, "lightning"),
            mini_heart: build_mini_icon(doc, "heart"),
            open_seat_avatar: build_open_seat_avatar(doc),
        }
    }

    pub fn powerup_sprite(&self, kind: PowerUpType) -> &HtmlCanvasElement {
        match kind {
            PowerUpType::Bomb => &self.pu_bomb,
            PowerUpType::Lightning => &self.pu_lightning,
            PowerUpType::Boot => &self.pu_boot,
            PowerUpType::Heart => &self.pu_heart,
        }
    }

    pub fn robot_sprite(&self, palette_id: &str, dir: Direction, frame: usize) -> &HtmlCanvasElement {
        &self.robots[palette_index(palette_id)][dir.index()][frame % 3]
    }

    pub fn render_avatar(
        &self,
        doc: &Document,
        recipe: &AvatarRecipe,
        target: &HtmlCanvasElement,
        grayscale: bool,
    ) {
        let (src, ctx) = make_canvas(doc, 24, 32);
        px(&ctx, 0, 0, 24, 32, "#ffffff");

        let skin = recipe.skin.as_str();
        let hair = recipe.hair_color.as_str();
        let shirt = recipe.shirt.as_str();

        // Shoulders & shirt
        px(&ctx, 4, 25, 16, 7, "#111111");
        px(&ctx, 5, 26, 14, 6, shirt);
        if recipe.accessory == "collar" {
            px(&ctx, 8, 26, 8, 2, "#fff266");
        } else {
            px(&ctx, 9, 28, 6, 2, "rgba(255,255,255,0.45)");
        }

        // Neck & ears
        px(&ctx, 9, 23, 6, 4, "#111111");
        px(&ctx, 10, 23, 4, 3, skin);
        px(&ctx, 4, 13, 3, 5, "#111111");
        px(&ctx, 5, 14, 2, 3, skin);
        px(&ctx, 17, 13, 3, 5, "#111111");
        px(&ctx, 17, 14, 2, 3, skin);

        // Head
        px(&ctx, 6, 7, 12, 17, "#111111");
        px(&ctx, 7, 6, 10, 19, "#111111");
        px(&ctx, 7, 8, 10, 15, skin);
        px(&ctx, 8, 7, 8, 17, skin);

        // Hair / headgear
        match recipe.hair_style.as_str() {
            "spiky" => {
                px(&ctx, 6, 5, 12, 3, hair);
                px(&ctx, 5, 3, 1, 3, hair);
                px(&ctx, 8, 2, 1, 4, hair);
                px(&ctx, 11, 1, 2, 4, hair);
                px(&ctx, 15, 2, 1, 4, hair);
                px(&ctx, 18, 3, 1, 3, hair);
            }
            "slick" => {
                px(&ctx, 6, 4, 12, 5, "#111111");
                px(&ctx, 7, 5, 10, 3, hair);
                px(&ctx, 9, 5, 4, 1, "#555555");
            }
            "bun" => {
                px(&ctx, 4, 5, 16, 6, "#111111");
                px(&ctx, 5, 6, 14, 4, hair);
                px(&ctx, 7, 3, 10, 4, "#111111");
                px(&ctx, 8, 4, 8, 3, hair);
                px(&ctx, 10, 4, 4, 1, "#fff299");
            }
            "crown" => {
                px(&ctx, 5, 4, 14, 5, "#111111");
                px(&ctx, 6, 5, 12, 3, hair);
                px(&ctx, 6, 2, 3, 4, "#111111");
                px(&ctx, 10, 1, 4, 5, "#111111");
                px(&ctx, 15, 2, 3, 4, "#111111");
                px(&ctx, 7, 3, 1, 3, "#f7e436");
                px(&ctx, 11, 2, 2, 4, "#f7e436");
                px(&ctx, 16, 3, 1, 3, "#f7e436");
                px(&ctx, 11, 6, 2, 1, "#e02424");
            }
            "tall" => {
                px(&ctx, 5, 2, 14, 8, "#111111");
                px(&ctx, 6, 3, 12, 6, hair);
                px(&ctx, 8, 3, 5, 2, "#ff6852");
            }
            "afro" => {
                px(&ctx, 4, 2, 16, 10, "#111111");
                px(&ctx, 5, 3, 14, 8, hair);
                px(&ctx, 7, 8, 10, 4, skin);
            }
            "mohawk" => {
                px(&ctx, 9, 1, 6, 7, "#111111");
                px(&ctx, 10, 2, 4, 6, hair);
                px(&ctx, 11, 2, 1, 4, "#ffffff");
            }
            _ => {
                px(&ctx, 5, 4, 14, 12, "#111111");
                px(&ctx, 6, 5, 12, 4, hair);
                px(&ctx, 6, 9, 12, 7, skin);
                px(&ctx, 5, 9, 2, 7, hair);
                px(&ctx, 17, 9, 2, 7, hair);
            }
        }

        // Eyes
        match recipe.eyes.as_str() {
            "shades" => {
                px(&ctx, 6, 12, 12, 4, "#111111");
                px(&ctx, 7, 13, 4, 2, "#222222");
                px(&ctx, 13, 13, 4, 2, "#222222");
                px(&ctx, 8, 13, 1, 1, "#88d8ff");
                px(&ctx, 14, 13, 1, 1, "#88d8ff");
            }
            "wide" => {
                px(&ctx, 7, 12, 4, 3, "#ffffff");
                px(&ctx, 13, 12, 4, 3, "#ffffff");
                px(&ctx, 9, 13, 2, 2, "#111111");
                px(&ctx, 14, 13, 2, 2, "#111111");
            }
            "lashes" => {
                px(&ctx, 7, 11, 4, 1, "#111111");
                px(&ctx, 13, 11, 4, 1, "#111111");
                px(&ctx, 8, 12, 3, 3, "#ffffff");
                px(&ctx, 13, 12, 3, 3, "#ffffff");
                px(&ctx, 9, 13, 1, 2, "#111111");
                px(&ctx, 14, 13, 1, 2, "#111111");
            }
            _ => {
                px(&ctx, 8, 12, 2, 3, "#111111");
                px(&ctx, 14, 12, 2, 3, "#111111");
                px(&ctx, 8, 12, 1, 1, "#ffffff");
                px(&ctx, 14, 12, 1, 1, "#ffffff");
            }
        }

        // Nose
        px(&ctx, 11, 15, 2, 3, "rgba(0,0,0,0.35)");

        // Mouth
        match recipe.mouth.as_str() {
            "grin" => {
                px(&ctx, 8, 19, 8, 3, "#111111");
                px(&ctx, 9, 19, 6, 1, "#ffffff");
                px(&ctx, 9, 20, 6, 1, "#e62222");
            }
            "smile" => {
                px(&ctx, 9, 20, 6, 1, "#111111");
                px(&ctx, 8, 19, 1, 1, "#111111");
                px(&ctx, 15, 19, 1, 1, "#111111");
            }
            "buck" => {
                px(&ctx, 9, 19, 6, 3, "#111111");
                px(&ctx, 10, 20, 2, 2, "#ffffff");
                px(&ctx, 13, 20, 1, 2, "#ffffff");
            }
            "flat" => {
                px(&ctx, 9, 20, 6, 1, "#111111");
            }
            _ => {
                px(&ctx, 9, 20, 5, 1, "#111111");
                px(&ctx, 14, 19, 2, 1, "#111111");
            }
        }

        if grayscale {
            if let Ok(img) = ctx.get_image_data(0.0, 0.0, 24.0, 32.0) {
                let mut data = img.data().0;
                for chunk in data.chunks_exact_mut(4) {
                    let g = (chunk[0] as f32 * 0.299
                        + chunk[1] as f32 * 0.587
                        + chunk[2] as f32 * 0.114) as u8;
                    chunk[0] = g;
                    chunk[1] = g;
                    chunk[2] = g;
                }
                if let Ok(gray_img) =
                    web_sys::ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(&data), 24, 32)
                {
                    let _ = ctx.put_image_data(&gray_img, 0.0, 0.0);
                }
            }
        }

        if let Ok(Some(tctx_obj)) = target.get_context("2d") {
            let tctx: CanvasRenderingContext2d = tctx_obj.dyn_into().unwrap();
            tctx.set_image_smoothing_enabled(false);
            let tw = target.width() as f64;
            let th = target.height() as f64;
            tctx.clear_rect(0.0, 0.0, tw, th);
            let _ = tctx.draw_image_with_html_canvas_element_and_dw_and_dh(&src, 0.0, 0.0, tw, th);
        }
    }
}

fn build_sand_tile(doc: &Document, variant: i32) -> HtmlCanvasElement {
    let (c, ctx) = make_canvas(doc, SPRITE_PX, SPRITE_PX);
    px(&ctx, 0, 0, SPRITE_PX as i32, SPRITE_PX as i32, "#d5b584");
    for y in 0..(SPRITE_PX as i32) {
        for x in 0..(SPRITE_PX as i32) {
            let r = hash2d(x + variant * 41, y + variant * 19, 901);
            if r < 0.14 {
                px(&ctx, x, y, 1, 1, "#c7a471");
            } else if r < 0.21 {
                px(&ctx, x, y, 1, 1, "#ba9662");
            } else if r > 0.87 {
                px(&ctx, x, y, 1, 1, "#e1c597");
            } else if r > 0.96 {
                px(&ctx, x, y, 1, 1, "#ebd2a8");
            }
        }
    }
    c
}

fn build_wall_tile(doc: &Document) -> HtmlCanvasElement {
    let w = SPRITE_PX as i32;
    let h = w + 4;
    let (c, ctx) = make_canvas(doc, SPRITE_PX, SPRITE_PX + 4);

    px(&ctx, 0, 0, w, h, "#3a4042");
    let top_h = 28;
    px(&ctx, 1, 1, w - 2, top_h, "#939b9d");
    px(&ctx, 1, 1, w - 2, 1, "#c6cecf");
    px(&ctx, 1, 1, 1, top_h, "#c6cecf");
    px(&ctx, 2, 2, w - 4, 1, "#abb3b5");
    px(&ctx, 2, 2, 1, top_h - 2, "#abb3b5");
    px(&ctx, 1, top_h, w - 2, 1, "#6b7375");
    px(&ctx, w - 2, 1, 1, top_h, "#757d7f");

    for y in (4..(top_h - 2)).step_by(2) {
        for x in (4..(w - 4)).step_by(3) {
            let r = hash2d(x, y, 42);
            if r < 0.15 {
                px(&ctx, x, y, 1, 1, "#878f91");
            } else if r > 0.88 {
                px(&ctx, x, y, 1, 1, "#a4acae");
            }
        }
    }

    for (rx, ry) in [(6, 6), (w - 9, 6), (6, top_h - 7), (w - 9, top_h - 7)] {
        px(&ctx, rx, ry, 2, 1, "#dce3e4");
        px(&ctx, rx, ry + 1, 1, 1, "#dce3e4");
        px(&ctx, rx + 1, ry + 1, 2, 2, "#4c5355");
        px(&ctx, rx + 1, ry + 1, 1, 1, "#61696b");
    }

    px(&ctx, 1, top_h + 1, w - 2, 7, "#666e70");
    px(&ctx, 1, top_h + 1, w - 2, 1, "#7b8385");
    px(&ctx, 1, top_h + 6, w - 2, 2, "#4b5254");
    px(&ctx, 2, top_h + 2, 2, 4, "#575f61");
    px(&ctx, w - 4, top_h + 2, 2, 4, "#575f61");
    px(&ctx, 0, h - 1, w, 1, "#262b2d");
    c
}

fn build_block_tile(doc: &Document) -> HtmlCanvasElement {
    let w = SPRITE_PX as i32;
    let h = w + 4;
    let (c, ctx) = make_canvas(doc, SPRITE_PX, SPRITE_PX + 4);

    px(&ctx, 0, 0, w, h, "#07487e");
    let top_h = 28;
    px(&ctx, 1, 1, w - 2, top_h, "#1289d6");
    px(&ctx, 2, 2, w - 4, 9, "#1d96e3");
    px(&ctx, 2, 11, w - 4, 9, "#148bd8");
    px(&ctx, 2, 20, w - 4, 8, "#0d7cc7");

    px(&ctx, 1, 1, w - 2, 1, "#64ccf8");
    px(&ctx, 1, 1, 1, top_h, "#64ccf8");
    px(&ctx, 2, 2, w - 4, 1, "#35aff0");
    px(&ctx, w - 2, 2, 1, top_h - 1, "#0a65a8");
    px(&ctx, 1, top_h, w - 2, 1, "#095f9e");

    // Upper-left white sparkle cluster
    px(&ctx, 5, 4, 1, 3, "#ffffff");
    px(&ctx, 4, 5, 3, 1, "#ffffff");
    px(&ctx, 10, 8, 2, 1, "#c8f2ff");
    px(&ctx, 10, 7, 1, 2, "#8ad9ff");
    px(&ctx, 5, 11, 1, 1, "#b6ecff");
    px(&ctx, 15, 4, 1, 1, "#7cd1ff");

    px(&ctx, 1, top_h + 1, w - 2, 7, "#0c68ad");
    px(&ctx, 1, top_h + 1, w - 2, 1, "#1b85cf");
    px(&ctx, 5, top_h + 2, 6, 3, "#157ac2");
    px(&ctx, 18, top_h + 2, 8, 4, "#0a5b99");
    px(&ctx, 1, top_h + 6, w - 2, 2, "#07487c");
    px(&ctx, 0, h - 1, w, 1, "#053157");
    c
}

fn build_bomb_sprite(doc: &Document, light_on: bool, urgent: bool) -> HtmlCanvasElement {
    let (c, ctx) = make_canvas(doc, SPRITE_PX, SPRITE_PX);
    px(&ctx, 5, 29, 23, 3, "rgba(0,0,0,0.28)");

    px(&ctx, 13, 2, 7, 8, "#111111");
    if light_on {
        px(&ctx, 14, 3, 5, 5, if urgent { "#ff4433" } else { "#ef1818" });
        px(&ctx, 15, 3, 2, 2, "#ff9c8a");
        px(&ctx, 12, 3, 1, 4, "rgba(255,60,40,0.45)");
        px(&ctx, 20, 3, 1, 4, "rgba(255,60,40,0.45)");
        px(&ctx, 14, 1, 5, 1, "rgba(255,80,50,0.5)");
    } else {
        px(&ctx, 14, 3, 5, 5, "#7c1212");
        px(&ctx, 15, 4, 2, 2, "#a82222");
    }
    px(&ctx, 11, 8, 11, 3, "#111111");
    px(&ctx, 12, 9, 9, 1, "#6a747c");

    for (x, y) in [(3, 14), (3, 21), (27, 14), (27, 21)] {
        px(&ctx, x, y, 3, 4, "#111111");
        px(&ctx, if x < 10 { x + 1 } else { x }, y + 1, 2, 2, "#8a959e");
    }

    px(&ctx, 5, 10, 23, 20, "#111111");
    px(&ctx, 6, 11, 21, 18, "#3b444c");
    px(&ctx, 6, 11, 21, 3, "#68747e");
    px(&ctx, 7, 11, 19, 1, "#85919b");

    for y in 15..28 {
        for x in 7..11 {
            px(&ctx, x, y, 1, 1, if (x + y) % 5 < 3 { "#f5df18" } else { "#181c20" });
        }
        for x in 22..26 {
            px(&ctx, x, y, 1, 1, if (x + y) % 5 < 3 { "#f5df18" } else { "#181c20" });
        }
    }

    px(&ctx, 11, 14, 11, 14, "#15191d");
    px(&ctx, 12, 15, 9, 12, "#252c33");
    px(&ctx, 16, 17, 2, 3, "#ffe619");
    px(&ctx, 15, 20, 4, 2, "#ffe619");
    px(&ctx, 16, 22, 2, 3, "#ffe619");
    px(&ctx, 7, 12, 1, 1, "#cfd8de");
    px(&ctx, 25, 12, 1, 1, "#cfd8de");
    px(&ctx, 7, 27, 1, 1, "#707b85");
    px(&ctx, 25, 27, 1, 1, "#707b85");
    c
}

fn build_powerup_tile(doc: &Document, kind: PowerUpType) -> HtmlCanvasElement {
    let (c, ctx) = make_canvas(doc, SPRITE_PX, SPRITE_PX);
    px(&ctx, 4, 30, 25, 2, "rgba(0,0,0,0.22)");
    px(&ctx, 5, 3, 23, 27, "#111111");
    px(&ctx, 3, 5, 27, 23, "#111111");
    px(&ctx, 4, 4, 25, 25, "#111111");

    px(&ctx, 5, 4, 23, 25, "#ffffff");
    px(&ctx, 4, 5, 25, 23, "#ffffff");

    px(&ctx, 6, 5, 21, 1, "#c2ecff");
    px(&ctx, 5, 6, 1, 21, "#c2ecff");
    px(&ctx, 6, 27, 21, 1, "#8ad2f5");
    px(&ctx, 27, 6, 1, 21, "#8ad2f5");

    px(&ctx, 7, 7, 2, 1, "#34a8eb");
    px(&ctx, 7, 7, 1, 2, "#34a8eb");
    px(&ctx, 24, 24, 2, 1, "#34a8eb");
    px(&ctx, 25, 23, 1, 2, "#34a8eb");

    match kind {
        PowerUpType::Bomb => {
            px(&ctx, 14, 7, 5, 5, "#111111");
            px(&ctx, 15, 8, 3, 3, "#f01c1c");
            px(&ctx, 15, 8, 1, 1, "#ff9a8a");
            px(&ctx, 9, 11, 15, 14, "#111111");
            px(&ctx, 10, 12, 13, 12, "#3d464f");
            px(&ctx, 10, 12, 13, 2, "#6d7882");
            px(&ctx, 10, 15, 2, 8, "#f5df18");
            px(&ctx, 21, 15, 2, 8, "#f5df18");
            px(&ctx, 10, 18, 2, 2, "#181c20");
            px(&ctx, 21, 20, 2, 2, "#181c20");
            px(&ctx, 13, 15, 7, 8, "#191f24");
            px(&ctx, 16, 17, 1, 4, "#ffe619");
        }
        PowerUpType::Lightning => {
            const BOLT: [(i32, i32, i32); 18] = [
                (15, 7, 7), (14, 8, 7), (13, 9, 6), (12, 10, 6), (11, 11, 6), (10, 12, 7),
                (10, 13, 12), (10, 14, 13), (14, 15, 9), (15, 16, 7), (14, 17, 7), (13, 18, 7),
                (12, 19, 7), (12, 20, 6), (11, 21, 6), (11, 22, 5), (10, 23, 4), (10, 24, 3),
            ];
            for (bx, by, bw) in BOLT {
                px(&ctx, bx - 1, by, bw + 2, 1, "#111111");
                px(&ctx, bx, by - 1, bw, 3, "#111111");
            }
            for (bx, by, bw) in BOLT {
                px(&ctx, bx, by, bw, 1, "#ffe619");
            }
            px(&ctx, 15, 8, 3, 2, "#fffab0");
            px(&ctx, 13, 11, 2, 2, "#fffab0");
            px(&ctx, 15, 16, 2, 2, "#fffab0");
        }
        PowerUpType::Boot => {
            px(&ctx, 6, 11, 10, 9, "#111111");
            px(&ctx, 7, 12, 8, 7, "#eaf7ff");
            px(&ctx, 7, 14, 6, 1, "#8ac6e8");
            px(&ctx, 8, 16, 6, 1, "#8ac6e8");
            px(&ctx, 9, 18, 5, 1, "#8ac6e8");
            px(&ctx, 14, 10, 9, 14, "#111111");
            px(&ctx, 14, 17, 13, 7, "#111111");
            px(&ctx, 15, 11, 7, 11, "#9c5a1c");
            px(&ctx, 15, 18, 11, 4, "#9c5a1c");
            px(&ctx, 16, 12, 3, 5, "#c88038");
            px(&ctx, 18, 19, 6, 2, "#c88038");
            px(&ctx, 15, 22, 11, 2, "#4a290b");
        }
        PowerUpType::Heart => draw_pixel_heart(&ctx, 8, 9, 17),
    }
    c
}

fn draw_pixel_heart(ctx: &CanvasRenderingContext2d, ox: i32, oy: i32, size: i32) {
    const ROWS: [&str; 13] = [
        "..BBBB...BBBB..",
        ".BrrrrB.BrrrrB.",
        "BrrwwrrBrrrrrrB",
        "BrrwrrrrrrrrrrB",
        "BrrrrrrrrrrrrrB",
        "BrrrrrrrrrrrrrB",
        ".BrrrrrrrrrrrB.",
        "..BrrrrrrrrrB..",
        "...BrrrrrrrB...",
        "....BrrrrrB....",
        ".....BrrrB.....",
        "......BrB......",
        ".......B.......",
    ];
    let scale = if size > 18 { 2 } else { 1 };
    let xs = ox + (size - 15 * scale) / 2;
    let ys = oy + (size - 13 * scale) / 2;
    for (r, row) in ROWS.iter().enumerate() {
        for (col, ch) in row.bytes().enumerate() {
            if ch == b'.' {
                continue;
            }
            let color = match ch {
                b'B' => "#1a0505",
                b'w' => "#ff9e96",
                _ => "#ee1a1a",
            };
            px(ctx, xs + (col as i32) * scale, ys + (r as i32) * scale, scale, scale, color);
        }
    }
}

fn build_heart_hud(doc: &Document) -> HtmlCanvasElement {
    let (c, ctx) = make_canvas(doc, 32, 28);
    draw_pixel_heart(&ctx, 1, 1, 30);
    c
}

fn build_mini_icon(doc: &Document, kind: &str) -> HtmlCanvasElement {
    let (c, ctx) = make_canvas(doc, 16, 16);
    match kind {
        "bomb" => {
            px(&ctx, 6, 1, 4, 4, "#111");
            px(&ctx, 7, 2, 2, 2, "#f22");
            px(&ctx, 2, 4, 12, 11, "#111");
            px(&ctx, 3, 5, 10, 9, "#48525c");
            px(&ctx, 3, 7, 2, 5, "#f5df18");
            px(&ctx, 11, 7, 2, 5, "#f5df18");
            px(&ctx, 6, 7, 4, 5, "#1a2026");
        }
        "lightning" => {
            px(&ctx, 7, 1, 5, 5, "#111");
            px(&ctx, 4, 5, 9, 5, "#111");
            px(&ctx, 6, 9, 5, 6, "#111");
            px(&ctx, 8, 2, 3, 4, "#ffe619");
            px(&ctx, 5, 6, 7, 3, "#ffe619");
            px(&ctx, 7, 9, 3, 5, "#ffe619");
        }
        _ => draw_pixel_heart(&ctx, 0, 1, 15),
    }
    c
}

fn build_robot_sprite(doc: &Document, pal: Palette, dir: Direction, frame: usize) -> HtmlCanvasElement {
    let w = SPRITE_PX as i32;
    let (c, ctx) = make_canvas(doc, SPRITE_PX, 40);

    let bob: i32 = if frame == 0 { 0 } else { -1 };
    let step_l: i32 = if frame == 1 { -2 } else if frame == 2 { 1 } else { 0 };
    let step_r: i32 = if frame == 2 { -2 } else if frame == 1 { 1 } else { 0 };

    px(&ctx, 7, 36, 19, 3, "rgba(0,0,0,0.32)");

    let is_side = matches!(dir, Direction::Left | Direction::Right);
    let flip = dir == Direction::Left;
    let draw_r = |x: i32, y: i32, rw: i32, rh: i32, col: &str| {
        let fx = if flip { w - x - rw } else { x };
        px(&ctx, fx, y, rw, rh, col);
    };

    if !is_side {
        let ly = 32 + step_l;
        let ry = 32 + step_r;
        px(&ctx, 8, ly, 7, 6, "#111111");
        px(&ctx, 9, ly + 1, 5, 4, "#7d4513");
        px(&ctx, 10, ly + 1, 2, 2, "#a96223");
        px(&ctx, 18, ry, 7, 6, "#111111");
        px(&ctx, 19, ry + 1, 5, 4, "#7d4513");
        px(&ctx, 20, ry + 1, 2, 2, "#a96223");

        let arm_y = 20 + bob;
        for ax in [3, 25] {
            px(&ctx, ax, arm_y, 5, 11, "#111111");
            px(&ctx, ax + 1, arm_y + 1, 3, 7, "#dce5ea");
            px(&ctx, ax + 1, arm_y + 3, 3, 1, "#97a7b0");
            px(&ctx, ax + 1, arm_y + 6, 3, 1, "#97a7b0");
            px(&ctx, ax, arm_y + 8, 5, 4, "#111111");
            px(&ctx, ax + 1, arm_y + 9, 1, 2, "#edf4f7");
            px(&ctx, ax + 3, arm_y + 9, 1, 2, "#edf4f7");
        }

        px(&ctx, 7, 17 + bob, 19, 16, "#111111");
        px(&ctx, 8, 18 + bob, 17, 14, pal.suit);
        px(&ctx, 6, 17 + bob, 21, 4, "#111111");
        px(&ctx, 7, 18 + bob, 19, 2, pal.suit_light);
        px(&ctx, 8, 29 + bob, 17, 3, pal.suit_dark);
        px(&ctx, 22, 20 + bob, 3, 10, pal.suit_dark);

        if dir == Direction::Down {
            px(&ctx, 11, 22 + bob, 3, 3, "#ffffff");
            px(&ctx, 17, 21 + bob, 4, 4, "#111111");
            px(&ctx, 18, 22 + bob, 2, 2, "#ffffff");
            px(&ctx, 17, 26 + bob, 4, 4, "#111111");
            px(&ctx, 18, 27 + bob, 2, 2, "#ff2e24");
        } else {
            px(&ctx, 11, 21 + bob, 11, 9, "#111111");
            px(&ctx, 12, 22 + bob, 9, 7, pal.suit_dark);
            px(&ctx, 14, 24 + bob, 5, 3, "#b0bec5");
        }

        px(&ctx, 13, 1 + bob, 7, 4, "#111111");
        px(&ctx, 14, 2 + bob, 5, 2, pal.suit_light);
        px(&ctx, 8, 4 + bob, 17, 14, "#111111");
        px(&ctx, 9, 3 + bob, 15, 15, "#111111");
        px(&ctx, 9, 5 + bob, 15, 12, "#3ebbf7");
        px(&ctx, 10, 4 + bob, 13, 5, "#6fd3ff");
        px(&ctx, 9, 13 + bob, 15, 4, "#167cc9");

        if dir == Direction::Down {
            px(&ctx, 12, 9 + bob, 9, 8, "#0c4373");
            px(&ctx, 13, 8 + bob, 7, 1, "#0c4373");
            px(&ctx, 13, 11 + bob, 3, 2, "#e4fbff");
            px(&ctx, 17, 11 + bob, 3, 2, "#e4fbff");
        } else {
            px(&ctx, 12, 9 + bob, 9, 8, "#0e4c80");
        }
        px(&ctx, 10, 6 + bob, 2, 3, "#ffffff");
        px(&ctx, 12, 5 + bob, 2, 1, "#ffffff");
    } else {
        draw_r(10, 32 + step_r, 8, 6, "#111111");
        draw_r(11, 33 + step_r, 6, 4, "#5e320c");
        draw_r(13, 32 + step_l, 10, 6, "#111111");
        draw_r(14, 33 + step_l, 8, 4, "#8a4c16");
        draw_r(16, 33 + step_l, 4, 2, "#b36b28");

        draw_r(5, 19 + bob, 5, 10, "#111111");
        draw_r(6, 20 + bob, 3, 8, pal.suit_dark);

        draw_r(8, 17 + bob, 16, 16, "#111111");
        draw_r(9, 18 + bob, 14, 14, pal.suit);
        draw_r(9, 18 + bob, 14, 2, pal.suit_light);
        draw_r(9, 29 + bob, 14, 3, pal.suit_dark);
        draw_r(19, 21 + bob, 3, 3, "#ffffff");
        draw_r(19, 26 + bob, 3, 3, "#ff2e24");

        let swing = if frame == 1 { 2 } else if frame == 2 { -1 } else { 0 };
        draw_r(13 + swing, 21 + bob, 10, 5, "#111111");
        draw_r(14 + swing, 22 + bob, 7, 3, "#e3ecf0");
        draw_r(16 + swing, 22 + bob, 1, 3, "#97a7b0");
        draw_r(21 + swing, 20 + bob, 4, 7, "#111111");
        draw_r(22 + swing, 21 + bob, 2, 2, "#f0f7fa");
        draw_r(22 + swing, 24 + bob, 2, 2, "#f0f7fa");

        draw_r(12, 1 + bob, 7, 4, "#111111");
        draw_r(13, 2 + bob, 5, 2, pal.suit_light);
        draw_r(8, 4 + bob, 16, 14, "#111111");
        draw_r(9, 3 + bob, 14, 15, "#111111");
        draw_r(9, 5 + bob, 14, 12, "#3ebbf7");
        draw_r(10, 4 + bob, 12, 5, "#6fd3ff");
        draw_r(9, 13 + bob, 14, 4, "#167cc9");
        draw_r(12, 9 + bob, 9, 8, "#0c4373");
        draw_r(17, 11 + bob, 4, 2, "#e4fbff");
        draw_r(10, 6 + bob, 2, 4, "#ffffff");
        draw_r(12, 5 + bob, 2, 1, "#ffffff");
    }

    c
}

fn build_death_crater(doc: &Document) -> HtmlCanvasElement {
    let (c, ctx) = make_canvas(doc, SPRITE_PX, SPRITE_PX);
    px(&ctx, 6, 22, 21, 7, "#0a0a0a");
    px(&ctx, 4, 24, 25, 4, "#0a0a0a");
    px(&ctx, 9, 20, 15, 10, "#0a0a0a");
    px(&ctx, 7, 27, 19, 1, "#2e3133");
    px(&ctx, 11, 29, 11, 1, "#2e3133");
    px(&ctx, 10, 14, 13, 11, "#090909");
    px(&ctx, 11, 13, 11, 12, "#090909");
    px(&ctx, 11, 15, 11, 8, "#2b9be0");
    px(&ctx, 12, 14, 9, 4, "#5cc5fa");
    px(&ctx, 12, 15, 2, 2, "#ffffff");
    px(&ctx, 17, 16, 1, 3, "#0d263b");
    px(&ctx, 18, 19, 2, 1, "#0d263b");
    px(&ctx, 14, 21, 6, 3, "#090909");
    c
}

fn build_open_seat_avatar(doc: &Document) -> HtmlCanvasElement {
    let (c, ctx) = make_canvas(doc, 24, 32);
    px(&ctx, 0, 0, 24, 32, "#ffffff");
    px(&ctx, 4, 25, 16, 7, "#111111");
    px(&ctx, 9, 22, 6, 4, "#111111");
    px(&ctx, 6, 7, 12, 16, "#111111");
    px(&ctx, 7, 6, 10, 18, "#111111");
    px(&ctx, 5, 12, 14, 6, "#111111");
    px(&ctx, 9, 10, 6, 2, "#ffffff");
    px(&ctx, 9, 12, 2, 1, "#ffffff");
    px(&ctx, 13, 12, 2, 3, "#ffffff");
    px(&ctx, 11, 14, 3, 2, "#ffffff");
    px(&ctx, 11, 16, 2, 2, "#ffffff");
    px(&ctx, 11, 19, 2, 2, "#ffffff");
    c
}
