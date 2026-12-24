use std::collections::HashMap;

use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Document, HtmlCanvasElement, ImageData};

use crate::config::{Direction, FaceConfig, PowerUpType, SuitColor, FACE_COUNT};

static GRAPHICS_RLE: &[u8] = include_bytes!("../assets/sprites/graphics.rle");
static FACES_RLE: &[u8] = include_bytes!("../assets/sprites/faces.rle");

// Exact magenta key colors in graphics.rle that represent the customizable robot suit
const SUIT_KEY_LIGHT: [u8; 3] = [171, 0, 147];
const SUIT_KEY_DARK: [u8; 3] = [71, 0, 61];

// [CUSTOM FEATURE] Exact ice-blue key colors in graphics.rle exclusive to the helmet face glass (visor)
const VISOR_KEY_LIGHT: [u8; 3] = [115, 190, 247];
const VISOR_KEY_DARK: [u8; 3] = [0, 96, 147];

#[derive(Clone, Copy)]
struct RobotRecolor {
    suit_light: [u8; 3],
    suit_dark: [u8; 3],
    visor_light: [u8; 3],
    visor_dark: [u8; 3],
}

// Exact horizontal cut rows inside each 29x39 face cell (y=1..40 in faces.rle)
const FACE_TOP_END: usize = 15; // Top hair/hat/forehead: y=1..15 (14px)
const FACE_MID_END: usize = 25; // Mid eyes/glasses/nose: y=15..25 (10px)
                                // Bot mouth/beard/shirt: y=25..40 (15px)

struct IndexedSheet {
    w: usize,
    h: usize,
    palette: Vec<[u8; 4]>,
    pixels: Vec<u8>,
}

impl IndexedSheet {
    fn decode(data: &[u8]) -> Self {
        if data.len() < 5 {
            return Self {
                w: 0,
                h: 0,
                palette: vec![[0, 0, 0, 0]],
                pixels: Vec::new(),
            };
        }
        let w = u16::from_le_bytes([data[0], data[1]]) as usize;
        let h = u16::from_le_bytes([data[2], data[3]]) as usize;
        let num_colors = data[4] as usize;
        let mut pos = 5;
        let mut palette = Vec::with_capacity(num_colors.max(1));
        for _ in 0..num_colors {
            if pos + 4 > data.len() {
                break;
            }
            palette.push([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
            pos += 4;
        }
        if palette.is_empty() {
            palette.push([0, 0, 0, 0]);
        }
        let total = w.saturating_mul(h);
        let mut pixels = Vec::with_capacity(total);
        while pos + 1 < data.len() && pixels.len() < total {
            let run = (data[pos] as usize).min(total - pixels.len());
            let idx = data[pos + 1];
            pos += 2;
            pixels.resize(pixels.len() + run, idx);
        }
        pixels.resize(total, 0);
        Self { w, h, palette, pixels }
    }

    fn pixel_rgba(&self, x: usize, y: usize) -> [u8; 4] {
        if x >= self.w || y >= self.h {
            return [0, 0, 0, 0];
        }
        let p_idx = self.pixels.get(y * self.w + x).copied().unwrap_or(0) as usize;
        self.palette.get(p_idx).copied().unwrap_or([0, 0, 0, 0])
    }

    fn slice_to_canvas(
        &self,
        doc: &Document,
        sx: usize,
        sy: usize,
        sw: usize,
        sh: usize,
        recolor: Option<RobotRecolor>,
    ) -> HtmlCanvasElement {
        let (canvas, ctx) = make_canvas(doc, sw as u32, sh as u32);
        let mut rgba = vec![0u8; sw * sh * 4];
        for row in 0..sh {
            let src_y = sy + row;
            if src_y >= self.h {
                continue;
            }
            for col in 0..sw {
                let src_x = sx + col;
                if src_x >= self.w {
                    continue;
                }
                let mut c = self.pixel_rgba(src_x, src_y);
                if c[3] > 0 {
                    if let Some(rc) = recolor {
                        let rgb = [c[0], c[1], c[2]];
                        if rgb == SUIT_KEY_LIGHT {
                            c[0] = rc.suit_light[0];
                            c[1] = rc.suit_light[1];
                            c[2] = rc.suit_light[2];
                        } else if rgb == SUIT_KEY_DARK {
                            c[0] = rc.suit_dark[0];
                            c[1] = rc.suit_dark[1];
                            c[2] = rc.suit_dark[2];
                        } else if rgb == VISOR_KEY_LIGHT {
                            c[0] = rc.visor_light[0];
                            c[1] = rc.visor_light[1];
                            c[2] = rc.visor_light[2];
                        } else if rgb == VISOR_KEY_DARK {
                            c[0] = rc.visor_dark[0];
                            c[1] = rc.visor_dark[1];
                            c[2] = rc.visor_dark[2];
                        }
                    }
                }
                let dst = (row * sw + col) * 4;
                rgba[dst] = c[0];
                rgba[dst + 1] = c[1];
                rgba[dst + 2] = c[2];
                rgba[dst + 3] = c[3];
            }
        }
        if let Ok(img) = ImageData::new_with_u8_clamped_array_and_sh(
            wasm_bindgen::Clamped(&rgba),
            sw as u32,
            sh as u32,
        ) {
            let _ = ctx.put_image_data(&img, 0.0, 0.0);
        }
        canvas
    }

    fn slice_rotated(
        &self,
        doc: &Document,
        sx: usize,
        sy: usize,
        sw: usize,
        sh: usize,
        quarter_turns_cw: u8,
    ) -> HtmlCanvasElement {
        let turns = quarter_turns_cw % 4;
        let (dw, dh) = if turns % 2 == 1 { (sh, sw) } else { (sw, sh) };
        let (canvas, ctx) = make_canvas(doc, dw as u32, dh as u32);
        let mut rgba = vec![0u8; dw * dh * 4];
        for row in 0..sh {
            let src_y = sy + row;
            if src_y >= self.h {
                continue;
            }
            for col in 0..sw {
                let src_x = sx + col;
                if src_x >= self.w {
                    continue;
                }
                let c = self.pixel_rgba(src_x, src_y);
                let (dx, dy) = match turns {
                    0 => (col, row),
                    1 => (sh - 1 - row, col),
                    2 => (sw - 1 - col, sh - 1 - row),
                    _ => (row, sw - 1 - col),
                };
                let dst = (dy * dw + dx) * 4;
                rgba[dst] = c[0];
                rgba[dst + 1] = c[1];
                rgba[dst + 2] = c[2];
                rgba[dst + 3] = c[3];
            }
        }
        if let Ok(img) = ImageData::new_with_u8_clamped_array_and_sh(
            wasm_bindgen::Clamped(&rgba),
            dw as u32,
            dh as u32,
        ) {
            let _ = ctx.put_image_data(&img, 0.0, 0.0);
        }
        canvas
    }
}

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

pub struct RobotSpriteSet {
    pub left: [HtmlCanvasElement; 5],
    pub right: [HtmlCanvasElement; 5],
    pub down: [HtmlCanvasElement; 5],
    pub up: [HtmlCanvasElement; 5],
    pub death: [HtmlCanvasElement; 5],
    pub victory: [HtmlCanvasElement; 3],
    pub zap: [HtmlCanvasElement; 2],
}

impl RobotSpriteSet {
    pub fn walk_frame(&self, dir: Direction, frame: usize) -> &HtmlCanvasElement {
        match dir {
            Direction::Left => &self.left[frame % 5],
            Direction::Right => &self.right[frame % 5],
            Direction::Down => &self.down[frame % 5],
            Direction::Up => &self.up[frame % 5],
        }
    }
}

pub struct SpriteAtlas {
    graphics: IndexedSheet,
    faces: IndexedSheet,

    // Row 0: Arena tiles (33x33) & sparkle dissolve
    pub sand_tile: HtmlCanvasElement,
    pub sand_under_wall: HtmlCanvasElement,
    pub sand_under_block: HtmlCanvasElement,
    pub wall_tile: HtmlCanvasElement,
    pub block_tile: HtmlCanvasElement,
    pub sparkles: [HtmlCanvasElement; 6],

    // Row 1 & 2: Bombs, 4-direction seamless Lightning beams (mid + tapered tip), Center blasts, Popping bubbles
    // Indexed by [quarter_turns_cw: 0=Right, 1=Down, 2=Left, 3=Up][anim_frame: 0..4]
    pub bomb_frames: [HtmlCanvasElement; 3],
    pub beam_mid: [[HtmlCanvasElement; 4]; 4],
    pub beam_tip: [[HtmlCanvasElement; 4]; 4],
    pub blast_center: [HtmlCanvasElement; 4],
    pub pop_bubbles: [HtmlCanvasElement; 3],

    // Animated Power-Up tiles (3 frames each, 33x32)
    pub pu_bomb: [HtmlCanvasElement; 3],
    pub pu_lightning: [HtmlCanvasElement; 3],
    pub pu_boot: [HtmlCanvasElement; 3],
    pub pu_heart: [HtmlCanvasElement; 3],

    // HUD hearts (large, medium, small for damage shrink pop) & mini stat icons
    pub heart_hud: HtmlCanvasElement,
    pub heart_hud_med: HtmlCanvasElement,
    pub heart_hud_small: HtmlCanvasElement,
    pub mini_bomb: HtmlCanvasElement,
    pub mini_lightning: HtmlCanvasElement,
    pub mini_heart: HtmlCanvasElement,
    pub open_seat_avatar: HtmlCanvasElement,

    // Dynamically recolored robot sprite sets keyed by (suit primary RGB, face glass RGB)
    robot_cache: HashMap<([u8; 3], [u8; 3]), RobotSpriteSet>,
}

impl SpriteAtlas {
    pub fn build(doc: &Document) -> Self {
        let graphics = IndexedSheet::decode(GRAPHICS_RLE);
        let faces = IndexedSheet::decode(FACES_RLE);

        let sand_tile = graphics.slice_to_canvas(doc, 0, 0, 33, 33, None);
        let sand_under_wall = graphics.slice_to_canvas(doc, 33, 0, 33, 33, None);
        let sand_under_block = graphics.slice_to_canvas(doc, 66, 0, 33, 33, None);
        let wall_tile = graphics.slice_to_canvas(doc, 99, 0, 33, 33, None);
        let block_tile = graphics.slice_to_canvas(doc, 132, 0, 33, 33, None);

        let sparkles = std::array::from_fn(|i| {
            graphics.slice_to_canvas(doc, 165 + i * 33, 0, 33, 33, None)
        });

        let bomb_frames = std::array::from_fn(|i| {
            graphics.slice_to_canvas(doc, i * 33, 33, 33, 33, None)
        });

        // Each 66x33 beam sprite in graphics.gif is [33x33 seamless middle][33x33 tapered end tip]
        // oriented rightward; pure 90-degree CW rotations align pixel-for-pixel with blast_center[frame].
        let beam_mid = std::array::from_fn(|turns| {
            std::array::from_fn(|frame| {
                graphics.slice_rotated(doc, 99 + frame * 66, 33, 33, 33, turns as u8)
            })
        });
        let beam_tip = std::array::from_fn(|turns| {
            std::array::from_fn(|frame| {
                graphics.slice_rotated(doc, 99 + frame * 66 + 33, 33, 33, 33, turns as u8)
            })
        });

        let blast_center = std::array::from_fn(|i| {
            graphics.slice_to_canvas(doc, i * 33, 66, 33, 33, None)
        });
        let pop_bubbles = std::array::from_fn(|i| {
            graphics.slice_to_canvas(doc, 132 + i * 33, 66, 33, 33, None)
        });

        let pu_bomb = std::array::from_fn(|i| {
            graphics.slice_to_canvas(doc, i * 33, 237, 33, 32, None)
        });
        let pu_lightning = std::array::from_fn(|i| {
            graphics.slice_to_canvas(doc, 99 + i * 33, 237, 33, 32, None)
        });
        let pu_boot = std::array::from_fn(|i| {
            graphics.slice_to_canvas(doc, 198 + i * 33, 237, 33, 32, None)
        });
        let pu_heart = std::array::from_fn(|i| {
            graphics.slice_to_canvas(doc, i * 33, 269, 33, 32, None)
        });

        let mini_bomb = graphics.slice_to_canvas(doc, 156, 191, 16, 14, None);
        let mini_lightning = graphics.slice_to_canvas(doc, 173, 191, 9, 14, None);
        let mini_heart = graphics.slice_to_canvas(doc, 185, 194, 12, 10, None);
        let heart_hud = graphics.slice_to_canvas(doc, 156, 206, 20, 17, None);
        let heart_hud_med = graphics.slice_to_canvas(doc, 179, 207, 15, 14, None);
        let heart_hud_small = graphics.slice_to_canvas(doc, 201, 210, 11, 9, None);

        Self {
            graphics,
            faces,
            sand_tile,
            sand_under_wall,
            sand_under_block,
            wall_tile,
            block_tile,
            sparkles,
            bomb_frames,
            beam_mid,
            beam_tip,
            blast_center,
            pop_bubbles,
            pu_bomb,
            pu_lightning,
            pu_boot,
            pu_heart,
            heart_hud,
            heart_hud_med,
            heart_hud_small,
            mini_bomb,
            mini_lightning,
            mini_heart,
            open_seat_avatar: build_open_seat_avatar(doc),
            robot_cache: HashMap::new(),
        }
    }

    pub fn ensure_robot_set(&mut self, doc: &Document, suit: &SuitColor) -> &RobotSpriteSet {
        let key = suit.cache_key();
        let g = &self.graphics;
        self.robot_cache.entry(key).or_insert_with(|| {
            let recolor = Some(RobotRecolor {
                suit_light: suit.primary,
                suit_dark: suit.dark,
                visor_light: suit.visor_light,
                visor_dark: suit.visor_dark,
            });
            RobotSpriteSet {
                left: std::array::from_fn(|i| g.slice_to_canvas(doc, i * 27, 99, 27, 46, recolor)),
                right: std::array::from_fn(|i| g.slice_to_canvas(doc, 135 + i * 27, 99, 27, 46, recolor)),
                down: std::array::from_fn(|i| g.slice_to_canvas(doc, i * 31, 145, 31, 46, recolor)),
                up: std::array::from_fn(|i| g.slice_to_canvas(doc, 155 + i * 31, 145, 31, 46, recolor)),
                death: std::array::from_fn(|i| g.slice_to_canvas(doc, i * 31, 191, 31, 46, recolor)),
                victory: std::array::from_fn(|i| g.slice_to_canvas(doc, 212 + i * 31, 191, 31, 46, recolor)),
                zap: std::array::from_fn(|i| g.slice_to_canvas(doc, i * 49, 370, 49, 46, recolor)),
            }
        })
    }

    pub fn get_robot_set(&self, key: ([u8; 3], [u8; 3])) -> Option<&RobotSpriteSet> {
        self.robot_cache.get(&key)
    }

    pub fn powerup_sprite(&self, kind: PowerUpType, frame: usize) -> &HtmlCanvasElement {
        let f = frame % 3;
        match kind {
            PowerUpType::Bomb => &self.pu_bomb[f],
            PowerUpType::Lightning => &self.pu_lightning[f],
            PowerUpType::Boot => &self.pu_boot[f],
            PowerUpType::Heart => &self.pu_heart[f],
        }
    }

    /// Composite a 29x39 customizable Ninja Games face from 3 horizontal slices of faces.rle
    pub fn render_face(
        &self,
        doc: &Document,
        face: &FaceConfig,
        target: &HtmlCanvasElement,
        grayscale: bool,
    ) {
        const FW: usize = 29;
        const FH: usize = 39;

        let top_idx = (face.top % FACE_COUNT) as usize;
        let mid_idx = (face.mid % FACE_COUNT) as usize;
        let bot_idx = (face.bot % FACE_COUNT) as usize;

        let mut rgba = vec![255u8; FW * FH * 4]; // crisp white portrait background

        for dy in 0..FH {
            let src_y = dy + 1; // skip top 1px black border in faces.gif
            let face_idx = if src_y < FACE_TOP_END {
                top_idx
            } else if src_y < FACE_MID_END {
                mid_idx
            } else {
                bot_idx
            };
            let src_x0 = face_idx * 30 + 1; // skip 1px black divider border

            for dx in 0..FW {
                let c = self.faces.pixel_rgba(src_x0 + dx, src_y);
                if c[3] > 0 {
                    let dst = (dy * FW + dx) * 4;
                    if grayscale {
                        let g = (c[0] as f32 * 0.299 + c[1] as f32 * 0.587 + c[2] as f32 * 0.114) as u8;
                        rgba[dst] = g;
                        rgba[dst + 1] = g;
                        rgba[dst + 2] = g;
                        rgba[dst + 3] = 255;
                    } else {
                        rgba[dst] = c[0];
                        rgba[dst + 1] = c[1];
                        rgba[dst + 2] = c[2];
                        rgba[dst + 3] = 255;
                    }
                }
            }
        }

        let (src, sctx) = make_canvas(doc, FW as u32, FH as u32);
        if let Ok(img) = ImageData::new_with_u8_clamped_array_and_sh(
            wasm_bindgen::Clamped(&rgba),
            FW as u32,
            FH as u32,
        ) {
            let _ = sctx.put_image_data(&img, 0.0, 0.0);
        }

        if let Ok(Some(tctx_obj)) = target.get_context("2d") {
            let Ok(tctx) = tctx_obj.dyn_into::<CanvasRenderingContext2d>() else {
                return;
            };
            tctx.set_image_smoothing_enabled(false);
            let tw = target.width() as f64;
            let th = target.height() as f64;
            tctx.clear_rect(0.0, 0.0, tw, th);
            let _ = tctx.draw_image_with_html_canvas_element_and_dw_and_dh(&src, 0.0, 0.0, tw, th);
        }
    }
}

fn build_open_seat_avatar(doc: &Document) -> HtmlCanvasElement {
    let (c, ctx) = make_canvas(doc, 29, 39);
    ctx.set_fill_style_str("#ffffff");
    ctx.fill_rect(0.0, 0.0, 29.0, 39.0);
    ctx.set_fill_style_str("#111111");
    ctx.fill_rect(5.0, 30.0, 19.0, 9.0);
    ctx.fill_rect(11.0, 26.0, 7.0, 5.0);
    ctx.fill_rect(7.0, 8.0, 15.0, 19.0);
    ctx.fill_rect(8.0, 6.0, 13.0, 22.0);
    ctx.fill_rect(6.0, 14.0, 17.0, 7.0);
    ctx.set_fill_style_str("#ffffff");
    ctx.fill_rect(11.0, 11.0, 7.0, 2.0);
    ctx.fill_rect(11.0, 13.0, 2.0, 2.0);
    ctx.fill_rect(16.0, 13.0, 2.0, 4.0);
    ctx.fill_rect(13.0, 16.0, 4.0, 2.0);
    ctx.fill_rect(13.0, 18.0, 3.0, 3.0);
    ctx.fill_rect(13.0, 23.0, 3.0, 2.0);
    c
}
