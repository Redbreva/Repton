//! 4x Hi-Res renderer (toggled live via F12).
//!
//! Loads all 51 individual 128×128 comic-illustrated sprite PNGs from `assets/sprites/`
//! and the 2 illustrated banners from `assets/screens/` (inspired by the 1985 Superior
//! Software Repton flyers), and renders all game text using native macOS CoreText fonts.

use crate::assets::{PASSWORDS, SCREEN_COLOURS};
use crate::game::{GameMode, ReptonGame};
use crate::mac_font::{MacFontRenderer, TextAlign};
use crate::video::{GAME_H, WIN_H, WIN_W};

/// 2× Retina super-sampled framebuffer dimensions for Hi-Res mode (`1920 × 1664`).
/// Gives native 1:1 Retina sharpness in windowed mode and razor-sharp CoreText
/// typography and 3D sprites in Full Screen.
pub const HIRES_SCALE: usize = 2;
pub const HIRES_W: usize = WIN_W * HIRES_SCALE; // 1920
pub const HIRES_GAME_H: usize = GAME_H * HIRES_SCALE; // 1536
pub const HIRES_H: usize = WIN_H * HIRES_SCALE; // 1664

const VIEW_X0: isize = 96 * HIRES_SCALE as isize; // 192
const PLAYFIELD_PX: usize = 768 * HIRES_SCALE; // 1536
const OBJ_PX: usize = 96 * HIRES_SCALE; // 192px per 4x4 object (48px per tile)
const TILE_PX: isize = 24 * HIRES_SCALE as isize; // 48

#[derive(Clone)]
struct RgbaImage {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl RgbaImage {
    fn load(rel_path: &str, embedded: &[u8]) -> Self {
        if let Ok(disk_bytes) = std::fs::read(rel_path) {
            return Self::from_png(&disk_bytes);
        }
        Self::from_png(embedded)
    }

    fn from_png(bytes: &[u8]) -> Self {
        let mut decoder = png::Decoder::new(bytes);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().expect("valid PNG header");
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).expect("valid PNG frame");
        let w = info.width as usize;
        let h = info.height as usize;
        let mut px = Vec::with_capacity(w * h);
        match info.color_type {
            png::ColorType::Rgba => {
                for c in buf[..w * h * 4].chunks_exact(4) {
                    px.push([c[0], c[1], c[2], c[3]]);
                }
            }
            png::ColorType::Rgb => {
                for c in buf[..w * h * 3].chunks_exact(3) {
                    px.push([c[0], c[1], c[2], 255]);
                }
            }
            other => panic!("unsupported PNG color type {:?}", other),
        }
        Self { w, h, px }
    }

    fn scaled(&self, dst_w: usize, dst_h: usize) -> Self {
        if self.w == dst_w && self.h == dst_h {
            return self.clone();
        }
        let mut px = Vec::with_capacity(dst_w * dst_h);
        let sx_scale = self.w as f64 / dst_w.max(1) as f64;
        let sy_scale = self.h as f64 / dst_h.max(1) as f64;
        for y in 0..dst_h {
            let fy = (y as f64 + 0.5) * sy_scale - 0.5;
            let y0 = (fy.floor() as isize).clamp(0, self.h as isize - 1) as usize;
            let y1 = (y0 + 1).min(self.h - 1);
            let ty = (fy - y0 as f64).clamp(0.0, 1.0);
            for x in 0..dst_w {
                let fx = (x as f64 + 0.5) * sx_scale - 0.5;
                let x0 = (fx.floor() as isize).clamp(0, self.w as isize - 1) as usize;
                let x1 = (x0 + 1).min(self.w - 1);
                let tx = (fx - x0 as f64).clamp(0.0, 1.0);

                let c00 = self.px[y0 * self.w + x0];
                let c10 = self.px[y0 * self.w + x1];
                let c01 = self.px[y1 * self.w + x0];
                let c11 = self.px[y1 * self.w + x1];
                let mut out = [0u8; 4];
                for ch in 0..4 {
                    let a = c00[ch] as f64 * (1.0 - tx) + c10[ch] as f64 * tx;
                    let b = c01[ch] as f64 * (1.0 - tx) + c11[ch] as f64 * tx;
                    out[ch] = (a * (1.0 - ty) + b * ty).round().clamp(0.0, 255.0) as u8;
                }
                px.push(out);
            }
        }
        Self {
            w: dst_w,
            h: dst_h,
            px,
        }
    }

    /// Shift terracotta red wall hues toward the BBC screen's physical colour (Blue, Magenta, Cyan)
    /// while preserving yellow trim, mortar, and black ink outlines.
    fn tinted_for_level_colour(&self, phys_col: u8) -> Self {
        if phys_col == 1 {
            return self.clone(); // Natural terracotta red
        }
        let mut out = self.clone();
        for p in out.px.iter_mut() {
            if p[3] == 0 {
                continue;
            }
            let r = p[0] as i32;
            let g = p[1] as i32;
            let b = p[2] as i32;
            // Detect terracotta red pixels (high R, lower G and B, not yellow trim)
            if r > 110 && r - g > 55 && r - b > 65 {
                let lum = r;
                match phys_col {
                    4 => {
                        // Sapphire blue
                        p[0] = (g * 7 / 10).clamp(0, 255) as u8;
                        p[1] = (g + 48).clamp(0, 255) as u8;
                        p[2] = lum.clamp(0, 255) as u8;
                    }
                    5 => {
                        // Amethyst magenta
                        p[0] = (lum * 9 / 10).clamp(0, 255) as u8;
                        p[1] = (g * 8 / 10).clamp(0, 255) as u8;
                        p[2] = (lum * 95 / 100).clamp(0, 255) as u8;
                    }
                    6 => {
                        // Deep teal cyan
                        p[0] = (g * 7 / 10).clamp(0, 255) as u8;
                        p[1] = (lum * 85 / 100).clamp(0, 255) as u8;
                        p[2] = (lum * 92 / 100).clamp(0, 255) as u8;
                    }
                    _ => {}
                }
            }
        }
        out
    }

    fn blit_clipped(
        &self,
        fb: &mut [u32],
        dx0: isize,
        dy0: isize,
        clip_x0: isize,
        clip_y0: isize,
        clip_x1: isize,
        clip_y1: isize,
    ) {
        let sx_start = (clip_x0 - dx0).max(0) as usize;
        let sy_start = (clip_y0 - dy0).max(0) as usize;
        let sx_end = ((clip_x1 - dx0).min(self.w as isize)).max(0) as usize;
        let sy_end = ((clip_y1 - dy0).min(self.h as isize)).max(0) as usize;
        if sx_start >= sx_end || sy_start >= sy_end {
            return;
        }
        for sy in sy_start..sy_end {
            let dy = (dy0 + sy as isize) as usize;
            let dst_row = dy * HIRES_W;
            let src_row = sy * self.w;
            for sx in sx_start..sx_end {
                let p = self.px[src_row + sx];
                let a = p[3] as u32;
                if a == 0 {
                    continue;
                }
                let dx = (dx0 + sx as isize) as usize;
                if a == 255 {
                    fb[dst_row + dx] = ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | (p[2] as u32);
                } else {
                    let inv = 255 - a;
                    let dst = fb[dst_row + dx];
                    let r = ((p[0] as u32 * a + ((dst >> 16) & 0xFF) * inv) / 255).min(255);
                    let g = ((p[1] as u32 * a + ((dst >> 8) & 0xFF) * inv) / 255).min(255);
                    let b = ((p[2] as u32 * a + (dst & 0xFF) * inv) / 255).min(255);
                    fb[dst_row + dx] = (r << 16) | (g << 8) | b;
                }
            }
        }
    }
}

pub struct HiResRenderer {
    /// 4 level colour variants (0=Red, 1=Blue, 2=Magenta, 3=Cyan) × 31 objects (0x00..0x1E) at 96×96
    objects: [Vec<RgbaImage>; 4],
    /// 31 objects at 48×48 for the Hi-Res mini-map
    minimap_objects: Vec<RgbaImage>,
    /// Repton standing icon at 48×48 for the Hi-Res mini-map position marker
    minimap_repton: RgbaImage,
    /// 16 Repton & explosion poses at 96×96
    repton_poses: Vec<RgbaImage>,
    /// Cracked egg, monster standing, monster left, monster right at 96×96
    egg_cracked: RgbaImage,
    monster_stand: RgbaImage,
    monster_left: RgbaImage,
    monster_right: RgbaImage,
    /// Illustrated banners
    logo_banner: RgbaImage,
    finished_banner: RgbaImage,
    /// Native macOS CoreText font renderer
    font: MacFontRenderer,
}

impl Default for HiResRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl HiResRenderer {
    pub fn new() -> Self {
        let raw_objs: [(&str, &[u8]); 31] = [
            ("assets/sprites/wall_brick_tl.png", include_bytes!("../assets/sprites/wall_brick_tl.png")),
            ("assets/sprites/wall_brick_tr.png", include_bytes!("../assets/sprites/wall_brick_tr.png")),
            ("assets/sprites/wall_brick_bl.png", include_bytes!("../assets/sprites/wall_brick_bl.png")),
            ("assets/sprites/wall_brick_br.png", include_bytes!("../assets/sprites/wall_brick_br.png")),
            ("assets/sprites/wall_brick_l.png", include_bytes!("../assets/sprites/wall_brick_l.png")),
            ("assets/sprites/wall_brick_r.png", include_bytes!("../assets/sprites/wall_brick_r.png")),
            ("assets/sprites/wall_brick_t.png", include_bytes!("../assets/sprites/wall_brick_t.png")),
            ("assets/sprites/wall_brick_b.png", include_bytes!("../assets/sprites/wall_brick_b.png")),
            ("assets/sprites/wall_brick_center.png", include_bytes!("../assets/sprites/wall_brick_center.png")),
            ("assets/sprites/wall_solid_tl.png", include_bytes!("../assets/sprites/wall_solid_tl.png")),
            ("assets/sprites/wall_solid_tr.png", include_bytes!("../assets/sprites/wall_solid_tr.png")),
            ("assets/sprites/wall_solid_bl.png", include_bytes!("../assets/sprites/wall_solid_bl.png")),
            ("assets/sprites/wall_solid_br.png", include_bytes!("../assets/sprites/wall_solid_br.png")),
            ("assets/sprites/wall_solid_l.png", include_bytes!("../assets/sprites/wall_solid_l.png")),
            ("assets/sprites/wall_solid_r.png", include_bytes!("../assets/sprites/wall_solid_r.png")),
            ("assets/sprites/wall_solid_t.png", include_bytes!("../assets/sprites/wall_solid_t.png")),
            ("assets/sprites/wall_solid_b.png", include_bytes!("../assets/sprites/wall_solid_b.png")),
            ("assets/sprites/wall_solid_center.png", include_bytes!("../assets/sprites/wall_solid_center.png")),
            ("assets/sprites/wall_yellow_bricks.png", include_bytes!("../assets/sprites/wall_yellow_bricks.png")),
            ("assets/sprites/wall_four_circles.png", include_bytes!("../assets/sprites/wall_four_circles.png")),
            ("assets/sprites/wall_two_ovals_v.png", include_bytes!("../assets/sprites/wall_two_ovals_v.png")),
            ("assets/sprites/wall_two_ovals_h.png", include_bytes!("../assets/sprites/wall_two_ovals_h.png")),
            ("assets/sprites/wall_brick_block.png", include_bytes!("../assets/sprites/wall_brick_block.png")),
            ("assets/sprites/safe.png", include_bytes!("../assets/sprites/safe.png")),
            ("assets/sprites/earth_1.png", include_bytes!("../assets/sprites/earth_1.png")),
            ("assets/sprites/earth_2.png", include_bytes!("../assets/sprites/earth_2.png")),
            ("assets/sprites/earth_mesh.png", include_bytes!("../assets/sprites/earth_mesh.png")),
            ("assets/sprites/key.png", include_bytes!("../assets/sprites/key.png")),
            ("assets/sprites/egg.png", include_bytes!("../assets/sprites/egg.png")),
            ("assets/sprites/rock.png", include_bytes!("../assets/sprites/rock.png")),
            ("assets/sprites/diamond.png", include_bytes!("../assets/sprites/diamond.png")),
        ];

        let base_96: Vec<RgbaImage> = raw_objs
            .iter()
            .map(|(p, b)| RgbaImage::load(p, b).scaled(OBJ_PX, OBJ_PX))
            .collect();
        let minimap_objects: Vec<RgbaImage> = raw_objs
            .iter()
            .map(|(p, b)| RgbaImage::load(p, b).scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE))
            .collect();

        let make_variant = |phys: u8| -> Vec<RgbaImage> {
            base_96
                .iter()
                .enumerate()
                .map(|(idx, img)| {
                    if idx <= 0x16 {
                        img.tinted_for_level_colour(phys)
                    } else {
                        img.clone()
                    }
                })
                .collect()
        };

        let objects = [
            make_variant(1), // Red
            make_variant(4), // Blue
            make_variant(5), // Magenta
            make_variant(6), // Cyan
        ];

        let raw_repton: [(&str, &[u8]); 16] = [
            ("assets/sprites/repton_climb_left.png", include_bytes!("../assets/sprites/repton_climb_left.png")),
            ("assets/sprites/repton_climb_right.png", include_bytes!("../assets/sprites/repton_climb_right.png")),
            ("assets/sprites/repton_walk_right_1.png", include_bytes!("../assets/sprites/repton_walk_right_1.png")),
            ("assets/sprites/repton_walk_right_2.png", include_bytes!("../assets/sprites/repton_walk_right_2.png")),
            ("assets/sprites/repton_walk_right_3.png", include_bytes!("../assets/sprites/repton_walk_right_3.png")),
            ("assets/sprites/repton_walk_right_4.png", include_bytes!("../assets/sprites/repton_walk_right_4.png")),
            ("assets/sprites/repton_walk_left_1.png", include_bytes!("../assets/sprites/repton_walk_left_1.png")),
            ("assets/sprites/repton_walk_left_2.png", include_bytes!("../assets/sprites/repton_walk_left_2.png")),
            ("assets/sprites/repton_walk_left_3.png", include_bytes!("../assets/sprites/repton_walk_left_3.png")),
            ("assets/sprites/repton_walk_left_4.png", include_bytes!("../assets/sprites/repton_walk_left_4.png")),
            ("assets/sprites/repton_stand.png", include_bytes!("../assets/sprites/repton_stand.png")),
            ("assets/sprites/repton_stand_look_right.png", include_bytes!("../assets/sprites/repton_stand_look_right.png")),
            ("assets/sprites/repton_stand_look_left.png", include_bytes!("../assets/sprites/repton_stand_look_left.png")),
            ("assets/sprites/explosion_big.png", include_bytes!("../assets/sprites/explosion_big.png")),
            ("assets/sprites/explosion_medium.png", include_bytes!("../assets/sprites/explosion_medium.png")),
            ("assets/sprites/explosion_small.png", include_bytes!("../assets/sprites/explosion_small.png")),
        ];
        let repton_poses: Vec<RgbaImage> = raw_repton
            .iter()
            .map(|(p, b)| RgbaImage::load(p, b).scaled(OBJ_PX, OBJ_PX))
            .collect();
        let minimap_repton = RgbaImage::load(
            "assets/sprites/repton_stand.png",
            include_bytes!("../assets/sprites/repton_stand.png"),
        )
        .scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE);

        let egg_cracked = RgbaImage::load(
            "assets/sprites/egg_cracked.png",
            include_bytes!("../assets/sprites/egg_cracked.png"),
        )
        .scaled(OBJ_PX, OBJ_PX);
        let monster_stand = RgbaImage::load(
            "assets/sprites/monster_standing.png",
            include_bytes!("../assets/sprites/monster_standing.png"),
        )
        .scaled(OBJ_PX, OBJ_PX);
        let monster_left = RgbaImage::load(
            "assets/sprites/monster_left_hand.png",
            include_bytes!("../assets/sprites/monster_left_hand.png"),
        )
        .scaled(OBJ_PX, OBJ_PX);
        let monster_right = RgbaImage::load(
            "assets/sprites/monster_right_hand.png",
            include_bytes!("../assets/sprites/monster_right_hand.png"),
        )
        .scaled(OBJ_PX, OBJ_PX);

        let logo_raw = RgbaImage::load(
            "assets/screens/repton_logo.png",
            include_bytes!("../assets/screens/repton_logo.png"),
        );
        let logo_banner = logo_raw.scaled(logo_raw.w * HIRES_SCALE, logo_raw.h * HIRES_SCALE);
        let finished_raw = RgbaImage::load(
            "assets/screens/repton_finished.png",
            include_bytes!("../assets/screens/repton_finished.png"),
        );
        let finished_banner =
            finished_raw.scaled(finished_raw.w * HIRES_SCALE, finished_raw.h * HIRES_SCALE);

        Self {
            objects,
            minimap_objects,
            minimap_repton,
            repton_poses,
            egg_cracked,
            monster_stand,
            monster_left,
            monster_right,
            logo_banner,
            finished_banner,
            font: MacFontRenderer::new(),
        }
    }

    fn variant_for_level(level: usize) -> usize {
        match SCREEN_COLOURS[level % 12] {
            4 => 1,
            5 => 2,
            6 => 3,
            _ => 0,
        }
    }

    pub fn render(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        match game.mode {
            GameMode::Status | GameMode::IntroMusic { .. } => self.render_status(game, fb),
            GameMode::Playing => self.render_playfield(game, fb, 32),
            GameMode::LevelDraw { row } => self.render_playfield(game, fb, row),
            GameMode::OutOfTime { .. } => {
                self.render_playfield(game, fb, 32);
                self.draw_overlay_banner(fb, "Out of time!", 0x00FF_E248);
            }
            GameMode::Dying { .. } => self.render_playfield(game, fb, 32),
            GameMode::Dissolve { passes_left, .. } => {
                self.render_playfield(game, fb, 32);
                // Smooth darken fade proportional to dissolve progress
                let keep = (passes_left as u32 * 18).min(255);
                for px in fb[..HIRES_W * HIRES_GAME_H].iter_mut() {
                    let r = (((*px >> 16) & 0xFF) * keep) / 255;
                    let g = (((*px >> 8) & 0xFF) * keep) / 255;
                    let b = ((*px & 0xFF) * keep) / 255;
                    *px = (r << 16) | (g << 8) | b;
                }
            }
            GameMode::MiniMap => self.render_minimap(game, fb),
            GameMode::PasswordEntry => self.render_password(game, fb, None),
            GameMode::PasswordFeedback { matched, .. } => {
                self.render_password(game, fb, Some(matched))
            }
            GameMode::HighScoreEntry => self.render_high_score_entry(game, fb),
            GameMode::HighScoreTable => self.render_high_score_table(game, fb),
            GameMode::Completed => self.render_completed(game, fb),
        }
    }

    /// Draw native macOS CoreText text using logical `960 × 768` coordinates,
    /// rasterized natively at 2× Retina resolution (`1920 × 1536`).
    #[allow(clippy::too_many_arguments)]
    fn draw_text_2x(
        &mut self,
        fb: &mut [u32],
        text: &str,
        x: isize,
        y: isize,
        size: f32,
        bold: bool,
        rgb: u32,
        align: TextAlign,
        shadow: bool,
    ) {
        self.font.draw_text(
            fb,
            HIRES_W,
            HIRES_GAME_H,
            text,
            x * HIRES_SCALE as isize,
            y * HIRES_SCALE as isize,
            size * HIRES_SCALE as f32,
            bold,
            rgb,
            align,
            shadow,
        );
    }

    fn fill_backdrop_gradient(&self, fb: &mut [u32], top: [u8; 3], bot: [u8; 3]) {
        for y in 0..HIRES_GAME_H {
            let t = y as f32 / (HIRES_GAME_H - 1) as f32;
            let r = (top[0] as f32 * (1.0 - t) + bot[0] as f32 * t) as u32;
            let g = (top[1] as f32 * (1.0 - t) + bot[1] as f32 * t) as u32;
            let b = (top[2] as f32 * (1.0 - t) + bot[2] as f32 * t) as u32;
            let col = (r << 16) | (g << 8) | b;
            fb[y * HIRES_W..(y + 1) * HIRES_W].fill(col);
        }
    }

    /// Fill rectangle given in logical `960 × 768` coordinates (scaled by `HIRES_SCALE`).
    fn fill_rect(fb: &mut [u32], x0: usize, y0: usize, w: usize, h: usize, col: u32) {
        let sx0 = (x0 * HIRES_SCALE).min(HIRES_W);
        let sy0 = (y0 * HIRES_SCALE).min(HIRES_GAME_H);
        let sx1 = ((x0 + w) * HIRES_SCALE).min(HIRES_W);
        let sy1 = ((y0 + h) * HIRES_SCALE).min(HIRES_GAME_H);
        for y in sy0..sy1 {
            fb[y * HIRES_W + sx0..y * HIRES_W + sx1].fill(col);
        }
    }

    fn stroke_rect(fb: &mut [u32], x0: usize, y0: usize, w: usize, h: usize, col: u32) {
        Self::fill_rect(fb, x0, y0, w, 2, col);
        Self::fill_rect(fb, x0, y0 + h.saturating_sub(2), w, 2, col);
        Self::fill_rect(fb, x0, y0, 2, h, col);
        Self::fill_rect(fb, x0 + w.saturating_sub(2), y0, 2, h, col);
    }

    fn render_playfield(&mut self, game: &ReptonGame, fb: &mut [u32], visible_rows: usize) {
        // Dark cavern frame in side margins
        let margin = VIEW_X0 as usize;
        for y in 0..HIRES_GAME_H {
            let row = &mut fb[y * HIRES_W..(y + 1) * HIRES_W];
            row[..margin].fill(0x000E_111A);
            row[margin + PLAYFIELD_PX..HIRES_W].fill(0x000E_111A);
        }
        // Subtle border around the playfield
        Self::fill_rect(fb, 94, 0, 2, GAME_H, 0x003A_4258);
        Self::fill_rect(fb, 96 + 768, 0, 2, GAME_H, 0x003A_4258);

        // Playfield background (flashes bright white when time < 300!)
        let bg = if game.is_flashing_white() {
            0x00F2_F5FF
        } else {
            0x0014_1B2D
        };
        Self::fill_rect(fb, 96, 0, 768, GAME_H, bg);

        let (vx_u8, vy_u8) = game.view_pos();
        let vx = (vx_u8 as i8) as isize;
        let vy = (vy_u8 as i8) as isize;
        let clip_x0 = VIEW_X0;
        let clip_x1 = VIEW_X0 + PLAYFIELD_PX as isize;
        let clip_y0 = 0isize;
        let clip_y1 = (visible_rows.min(32) as isize) * TILE_PX;

        let map = game.map_objects();
        let var_idx = Self::variant_for_level(game.level);
        let obj_sprites = &self.objects[var_idx];

        // Object grid bounds visible in the 32x32 tile viewport
        let ox_min = vx.div_euclid(4) - 1;
        let ox_max = (vx + 31).div_euclid(4) + 1;
        let oy_min = vy.div_euclid(4) - 1;
        let oy_max = (vy + 31).div_euclid(4) + 1;

        for oy in oy_min..=oy_max {
            for ox in ox_min..=ox_max {
                let obj = if (0..32).contains(&ox) && (0..32).contains(&oy) {
                    map[(oy as usize) * 32 + (ox as usize)]
                } else {
                    0x16 // Off-map brick border
                };
                if obj >= 31 {
                    continue; // Empty (0x1F) or Repton marker
                }
                let sx = VIEW_X0 + (ox * 4 - vx) * TILE_PX;
                let sy = (oy * 4 - vy) * TILE_PX;
                obj_sprites[obj as usize].blit_clipped(
                    fb, sx, sy, clip_x0, clip_y0, clip_x1, clip_y1,
                );
            }
        }

        // Draw active monsters / cracked eggs
        let monster_hand_right = (game.main_loop_counter() & 0x08) != 0;
        for (mx, my, wait) in game.active_monsters() {
            let sx = VIEW_X0 + ((mx.wrapping_sub(vx_u8) as i8) as isize) * TILE_PX;
            let sy = ((my.wrapping_sub(vy_u8) as i8) as isize) * TILE_PX;
            let sprite = if wait < 64 {
                &self.egg_cracked
            } else if wait < 128 {
                &self.monster_stand
            } else if monster_hand_right {
                &self.monster_right
            } else {
                &self.monster_left
            };
            sprite.blit_clipped(fb, sx, sy, clip_x0, clip_y0, clip_x1, clip_y1);
        }

        // Draw Repton (or death explosion) at centre (14, 14)
        let hide_repton = matches!(game.mode, GameMode::Dying { step, .. } if step >= 6);
        if !hide_repton {
            let pose = game.repton_pose() & 15;
            let rx = VIEW_X0 + 14 * TILE_PX;
            let ry = 14 * TILE_PX;
            self.repton_poses[pose].blit_clipped(fb, rx, ry, clip_x0, clip_y0, clip_x1, clip_y1);
        }
    }

    fn render_status(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        let hw = HIRES_W as isize;
        let hh = HIRES_GAME_H as isize;
        self.fill_backdrop_gradient(fb, [18, 28, 52], [10, 14, 26]);

        // Decorative brick pillars on left/right
        let brick = &self.objects[0][0x16];
        for row in 0..8usize {
            let y = (row * OBJ_PX) as isize;
            brick.blit_clipped(fb, -44 * s, y, 0, 0, 52 * s, hh);
            brick.blit_clipped(fb, hw - 52 * s, y, hw - 52 * s, 0, hw, hh);
        }

        // Illustrated metallic REPTON logo banner
        self.logo_banner.blit_clipped(fb, 96 * s, 14 * s, 0, 0, hw, hh);

        // Decorative sprites flanking the status panel (flyer style!)
        self.repton_poses[10].blit_clipped(fb, 108 * s, 280 * s, 0, 0, hw, hh);
        self.objects[0][0x1E].blit_clipped(fb, 108 * s, 410 * s, 0, 0, hw, hh);
        self.objects[0][0x1D].blit_clipped(fb, 756 * s, 280 * s, 0, 0, hw, hh);
        self.monster_left.blit_clipped(fb, 756 * s, 410 * s, 0, 0, hw, hh);

        // Subtitle in native macOS font (2× Retina crisp)
        self.draw_text_2x(
            fb,
            "By Superior Software",
            WIN_W as isize / 2,
            216,
            24.0,
            true,
            0x00FF_E252,
            TextAlign::Center,
            true,
        );

        // Status info card
        Self::fill_rect(fb, 232, 254, 496, 338, 0x0016_2036);
        Self::stroke_rect(fb, 232, 254, 496, 338, 0x0046_5A82);

        let diamonds_str = if game.diamonds_left >= 10 {
            "Plenty!".to_string()
        } else {
            format!("{}", game.diamonds_left)
        };
        let screen_letter = (b'A' + (game.level as u8)) as char;
        let rows: [(&str, String, &str); 9] = [
            ("Score", format!("{}", game.score), ""),
            ("Hi-score", format!("{}", game.hi_score), ""),
            ("Time", format!("{}", game.time_left), ""),
            ("Lives", format!("{}", (game.lives + 1).max(0)), ""),
            ("Diamonds", diamonds_str, ""),
            ("Screen", format!("{}", screen_letter), "(M - Map)"),
            ("Sound", if game.sound_on { "On" } else { "Off" }.to_string(), "(S / Q)"),
            ("Music", if game.music_on { "On" } else { "Off" }.to_string(), "(D / W)"),
            ("Password", PASSWORDS[game.level % 12].to_string(), ""),
        ];

        for (i, (label, val, hint)) in rows.iter().enumerate() {
            let y = 266 + (i as isize) * 35;
            self.draw_text_2x(
                fb,
                &format!("{} :", label),
                420,
                y,
                21.0,
                false,
                0x008A_E898,
                TextAlign::Right,
                true,
            );
            self.draw_text_2x(
                fb,
                val,
                442,
                y,
                21.0,
                true,
                0x00FF_F4D0,
                TextAlign::Left,
                true,
            );
            if !hint.is_empty() {
                self.draw_text_2x(
                    fb,
                    hint,
                    708,
                    y + 2,
                    16.0,
                    false,
                    0x0094_A6C8,
                    TextAlign::Right,
                    false,
                );
            }
        }

        // Bottom control hints in crisp 2× Retina macOS native font
        let prompt4 = if game.is_new_game_unstarted() {
            "Press P to enter password"
        } else {
            "Press R to restart game"
        };
        let hints = [
            ("Press ESCAPE to kill yourself", 0x00E8_8878),
            ("Press RETURN to get back here", 0x00C8_D6F0),
            ("Press SPACE to play game", 0x00FF_E458),
            (prompt4, 0x0094_E8A8),
        ];
        for (i, (text, col)) in hints.iter().enumerate() {
            self.draw_text_2x(
                fb,
                text,
                WIN_W as isize / 2,
                610 + (i as isize) * 34,
                21.0,
                i == 2,
                *col,
                TextAlign::Center,
                true,
            );
        }
    }

    fn render_minimap(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let mm_tile = 24 * HIRES_SCALE;
        Self::fill_rect(fb, 0, 0, WIN_W, GAME_H, 0x000E_111A);
        Self::fill_rect(fb, 96, 0, 768, GAME_H, 0x0010_1828);
        let map = game.map_objects();
        for y in 0..32usize {
            for x in 0..32usize {
                let obj = map[y * 32 + x] as usize;
                if obj < 31 {
                    self.minimap_objects[obj].blit_clipped(
                        fb,
                        VIEW_X0 + (x * mm_tile) as isize,
                        (y * mm_tile) as isize,
                        VIEW_X0,
                        0,
                        VIEW_X0 + PLAYFIELD_PX as isize,
                        HIRES_GAME_H as isize,
                    );
                }
            }
        }
        // Draw pulsing current position marker (Repton icon + bright glowing reticle)
        let (rx, ry) = game.repton_map_pos();
        let blink = (game.main_loop_counter() & 0x10) == 0;
        let mx = VIEW_X0 + (rx * mm_tile) as isize;
        let my = (ry * mm_tile) as isize;
        let lx = 96 + rx * 24;
        let ly = ry * 24;
        // Soft highlight fill behind Repton so he pops against any wall/earth/empty tile
        let bg_col = if blink { 0x0024_3C5A } else { 0x0018_283E };
        Self::fill_rect(fb, lx, ly, 24, 24, bg_col);
        self.minimap_repton.blit_clipped(
            fb,
            mx,
            my,
            VIEW_X0,
            0,
            VIEW_X0 + PLAYFIELD_PX as isize,
            HIRES_GAME_H as isize,
        );
        let ring_col = if blink { 0x00FF_E848 } else { 0x0052_F0FF };
        Self::stroke_rect(fb, lx.saturating_sub(2), ly.saturating_sub(2), 28, 28, ring_col);
        if blink {
            Self::stroke_rect(fb, lx.saturating_sub(4), ly.saturating_sub(4), 32, 32, 0x00FF_FFFF);
        }

        // Subtle label in left/right margin
        let title = format!("MAP {}", (b'A' + game.level as u8) as char);
        self.draw_text_2x(
            fb,
            &title,
            48,
            340,
            18.0,
            true,
            0x00FF_E252,
            TextAlign::Center,
            true,
        );
        self.draw_text_2x(
            fb,
            "SPACE",
            WIN_W as isize - 48,
            340,
            16.0,
            true,
            0x00A8_C2E8,
            TextAlign::Center,
            true,
        );
    }

    fn render_password(&mut self, game: &ReptonGame, fb: &mut [u32], feedback: Option<bool>) {
        let s = HIRES_SCALE as isize;
        let hw = HIRES_W as isize;
        let hh = HIRES_GAME_H as isize;
        self.fill_backdrop_gradient(fb, [18, 28, 52], [10, 14, 26]);
        self.logo_banner.blit_clipped(fb, 96 * s, 28 * s, 0, 0, hw, hh);

        self.draw_text_2x(
            fb,
            "Enter password:",
            WIN_W as isize / 2,
            280,
            28.0,
            true,
            0x00FF_E252,
            TextAlign::Center,
            true,
        );

        Self::fill_rect(fb, 240, 340, 480, 62, 0x0010_182A);
        Self::stroke_rect(fb, 240, 340, 480, 62, 0x006A_8EC8);

        let display = format!("{}_", game.text_buf);
        self.draw_text_2x(
            fb,
            &display,
            WIN_W as isize / 2,
            354,
            28.0,
            true,
            0x00FF_FFFF,
            TextAlign::Center,
            true,
        );

        if let Some(matched) = feedback {
            let (msg, col) = if matched {
                (format!("Screen {}", (b'A' + game.level as u8) as char), 0x0082_F098)
            } else {
                ("Password not recognised".to_string(), 0x00FF_6858)
            };
            self.draw_text_2x(
                fb,
                &msg,
                WIN_W as isize / 2,
                448,
                26.0,
                true,
                col,
                TextAlign::Center,
                true,
            );
        }
    }

    fn render_high_score_entry(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        let hw = HIRES_W as isize;
        let hh = HIRES_GAME_H as isize;
        self.fill_backdrop_gradient(fb, [18, 28, 52], [10, 14, 26]);
        self.logo_banner.blit_clipped(fb, 96 * s, 36 * s, 0, 0, hw, hh);

        self.draw_text_2x(
            fb,
            "Congratulations! Enter your name:",
            WIN_W as isize / 2,
            300,
            28.0,
            true,
            0x00FF_E252,
            TextAlign::Center,
            true,
        );

        Self::fill_rect(fb, 220, 370, 520, 64, 0x0010_182A);
        Self::stroke_rect(fb, 220, 370, 520, 64, 0x0082_E898);

        let display = format!("{}_", game.text_buf);
        self.draw_text_2x(
            fb,
            &display,
            WIN_W as isize / 2,
            384,
            28.0,
            true,
            0x00FF_FFFF,
            TextAlign::Center,
            true,
        );
    }

    fn render_high_score_table(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        let hw = HIRES_W as isize;
        let hh = HIRES_GAME_H as isize;
        self.fill_backdrop_gradient(fb, [18, 28, 52], [10, 14, 26]);
        self.logo_banner.blit_clipped(fb, 96 * s, 16 * s, 0, 0, hw, hh);

        self.draw_text_2x(
            fb,
            "By Superior Software — High Scores",
            WIN_W as isize / 2,
            218,
            22.0,
            true,
            0x00FF_E252,
            TextAlign::Center,
            true,
        );

        Self::fill_rect(fb, 180, 260, 600, 368, 0x0016_2036);
        Self::stroke_rect(fb, 180, 260, 600, 368, 0x0046_5A82);

        for (i, (sc, name)) in game.high_scores_list().into_iter().take(8).enumerate() {
            let y = 276 + (i as isize) * 42;
            self.draw_text_2x(
                fb,
                &format!("{}.", i + 1),
                212,
                y,
                22.0,
                true,
                0x00FF_E252,
                TextAlign::Left,
                true,
            );
            self.draw_text_2x(
                fb,
                &format!("{}", sc),
                350,
                y,
                22.0,
                true,
                0x008A_E898,
                TextAlign::Right,
                true,
            );
            self.draw_text_2x(
                fb,
                name,
                384,
                y,
                22.0,
                false,
                0x00F0_F4FF,
                TextAlign::Left,
                true,
            );
        }

        self.draw_text_2x(
            fb,
            &format!("Last Score : {}", game.score),
            WIN_W as isize / 2,
            646,
            22.0,
            true,
            0x00FF_E252,
            TextAlign::Center,
            true,
        );
        self.draw_text_2x(
            fb,
            "Press SPACE BAR to play",
            WIN_W as isize / 2,
            694,
            24.0,
            true,
            0x00FF_FFFF,
            TextAlign::Center,
            true,
        );
    }

    fn render_completed(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        let hw = HIRES_W as isize;
        let hh = HIRES_GAME_H as isize;
        self.fill_backdrop_gradient(fb, [20, 32, 62], [10, 14, 28]);
        self.finished_banner
            .blit_clipped(fb, 96 * s, 80 * s, 0, 0, hw, hh);

        // Celebratory Repton + Diamonds
        self.repton_poses[10].blit_clipped(fb, 432 * s, 290 * s, 0, 0, hw, hh);
        self.objects[0][0x1E].blit_clipped(fb, 280 * s, 290 * s, 0, 0, hw, hh);
        self.objects[0][0x1E].blit_clipped(fb, 584 * s, 290 * s, 0, 0, hw, hh);

        let msg = if game.started_on_level == 0 {
            "Amazing! Now try again."
        } else {
            "Well done. Now do that from the very start of screen one."
        };
        self.draw_text_2x(
            fb,
            msg,
            WIN_W as isize / 2,
            450,
            26.0,
            true,
            0x00FF_E252,
            TextAlign::Center,
            true,
        );
        self.draw_text_2x(
            fb,
            "Press SPACE to continue",
            WIN_W as isize / 2,
            620,
            24.0,
            true,
            0x00FF_FFFF,
            TextAlign::Center,
            true,
        );
    }

    fn draw_overlay_banner(&mut self, fb: &mut [u32], text: &str, color: u32) {
        Self::fill_rect(fb, 280, 332, 400, 96, 0x0014_1828);
        Self::stroke_rect(fb, 280, 332, 400, 96, color);
        self.draw_text_2x(
            fb,
            text,
            WIN_W as isize / 2,
            358,
            34.0,
            true,
            color,
            TextAlign::Center,
            true,
        );
    }
}
