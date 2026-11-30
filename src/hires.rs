//! 4× Hi-Res renderer (toggled live via F12), rendered natively at 2× Retina (`1920 × 1664`).
//!
//! Loads all 51 individual 128×128 sprite PNGs from `assets/sprites/` (with crash-proof
//! fallback to `include_bytes!`) and the 2 illustrated banners from `assets/screens/`,
//! packs opaque tiles for fast row `copy_from_slice` blitting, shares untinted objects
//! across level palettes, and renders all text natively via macOS CoreText (`Avenir Next`).

use crate::game::{GameMode, ReptonGame};
use crate::mac_font::{MacFontRenderer, TextAlign, TextStyle};
use crate::repton3::r3_obj;
use crate::video::{GAME_H, WIN_H, WIN_W};

/// 2× Retina super-sampled framebuffer dimensions for Hi-Res mode (`1920 × 1664`).
pub const HIRES_SCALE: usize = 2;
pub const HIRES_W: usize = WIN_W * HIRES_SCALE; // 1920
pub const HIRES_GAME_H: usize = GAME_H * HIRES_SCALE; // 1536
pub const HIRES_H: usize = WIN_H * HIRES_SCALE; // 1664

const VIEW_X0: isize = 96 * HIRES_SCALE as isize; // 192
const PLAYFIELD_PX: usize = 768 * HIRES_SCALE; // 1536
const OBJ_PX: usize = 96 * HIRES_SCALE; // 192px per 4×4 object (48px per tile)
const TILE_PX: isize = 24 * HIRES_SCALE as isize; // 48
const WALL_COUNT: usize = 0x17; // Objects 0x00..=0x16 are level-tinted walls; 0x17..=0x1E are shared

#[derive(Clone, Copy)]
struct ClipRect {
    x0: isize,
    y0: isize,
    x1: isize,
    y1: isize,
}

const FULL_CLIP: ClipRect = ClipRect {
    x0: 0,
    y0: 0,
    x1: HIRES_W as isize,
    y1: HIRES_GAME_H as isize,
};

#[derive(Clone)]
struct RgbaImage {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl RgbaImage {
    fn load(rel_path: &str, embedded: &[u8]) -> Self {
        if let Ok(disk_bytes) = std::fs::read(rel_path) {
            if let Some(img) = Self::from_png(&disk_bytes) {
                return img;
            }
        }
        Self::from_png(embedded).expect("embedded PNG asset must be valid")
    }

    fn from_png(bytes: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(bytes);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let w = info.width as usize;
        let h = info.height as usize;
        let mut px = Vec::with_capacity(w * h);
        match info.color_type {
            png::ColorType::Rgba => {
                let (chunks, _) = buf[..w * h * 4].as_chunks::<4>();
                px.extend_from_slice(chunks);
            }
            png::ColorType::Rgb => {
                let (chunks, _) = buf[..w * h * 3].as_chunks::<3>();
                for &[r, g, b] in chunks {
                    px.push([r, g, b, 255]);
                }
            }
            _ => return None,
        }
        Some(Self { w, h, px })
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
    /// while preserving amber trim, mortar, and ink outlines.
    fn tinted_for_level_colour(&self, phys_col: u8) -> Self {
        if phys_col == 1 {
            return self.clone();
        }
        let mut out = self.clone();
        for p in out.px.iter_mut() {
            if p[3] == 0 {
                continue;
            }
            let r = p[0] as i32;
            let g = p[1] as i32;
            let b = p[2] as i32;
            if r > 110 && r - g > 55 && r - b > 65 {
                let lum = r;
                match phys_col {
                    4 => {
                        p[0] = (g * 7 / 10).clamp(0, 255) as u8;
                        p[1] = (g + 48).clamp(0, 255) as u8;
                        p[2] = lum.clamp(0, 255) as u8;
                    }
                    5 => {
                        p[0] = (lum * 9 / 10).clamp(0, 255) as u8;
                        p[1] = (g * 8 / 10).clamp(0, 255) as u8;
                        p[2] = (lum * 95 / 100).clamp(0, 255) as u8;
                    }
                    6 => {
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

    fn into_sprite(self) -> Sprite {
        if self.px.iter().all(|p| p[3] == 255) {
            let packed = self
                .px
                .into_iter()
                .map(|p| ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | (p[2] as u32))
                .collect();
            Sprite {
                w: self.w,
                h: self.h,
                pixels: SpritePixels::Opaque(packed),
            }
        } else {
            Sprite {
                w: self.w,
                h: self.h,
                pixels: SpritePixels::Alpha(self.px),
            }
        }
    }
}

#[derive(Clone)]
enum SpritePixels {
    Opaque(Vec<u32>),
    Alpha(Vec<[u8; 4]>),
}

#[derive(Clone)]
struct Sprite {
    w: usize,
    h: usize,
    pixels: SpritePixels,
}

impl Sprite {
    fn blit_clipped(&self, fb: &mut [u32], dx0: isize, dy0: isize, clip: ClipRect) {
        let sx_start = (clip.x0 - dx0).max(0) as usize;
        let sy_start = (clip.y0 - dy0).max(0) as usize;
        let sx_end = ((clip.x1 - dx0).min(self.w as isize)).max(0) as usize;
        let sy_end = ((clip.y1 - dy0).min(self.h as isize)).max(0) as usize;
        if sx_start >= sx_end || sy_start >= sy_end {
            return;
        }
        let span = sx_end - sx_start;
        let dx_start = (dx0 + sx_start as isize) as usize;

        match &self.pixels {
            SpritePixels::Opaque(packed) => {
                for sy in sy_start..sy_end {
                    let dy = (dy0 + sy as isize) as usize;
                    let src_off = sy * self.w + sx_start;
                    let dst_off = dy * HIRES_W + dx_start;
                    fb[dst_off..dst_off + span].copy_from_slice(&packed[src_off..src_off + span]);
                }
            }
            SpritePixels::Alpha(px) => {
                for sy in sy_start..sy_end {
                    let dy = (dy0 + sy as isize) as usize;
                    let dst_row = dy * HIRES_W;
                    let src_row = sy * self.w;
                    for sx in sx_start..sx_end {
                        let p = px[src_row + sx];
                        let a = p[3] as u32;
                        if a == 0 {
                            continue;
                        }
                        let dx = (dx0 + sx as isize) as usize;
                        if a == 255 {
                            fb[dst_row + dx] =
                                ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | (p[2] as u32);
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
    }
}

pub struct HiResRenderer {
    /// 4 level colour variants (0=Red, 1=Blue, 2=Magenta, 3=Cyan) × 23 wall objects (0x00..=0x16)
    wall_variants: [Vec<Sprite>; 4],
    /// 8 untinted interactive/terrain objects (0x17..=0x1E) shared across all levels
    shared_objects: Vec<Sprite>,
    /// 31 objects at 48×48 for the Hi-Res mini-map
    minimap_objects: Vec<Sprite>,
    /// Repton standing icon at 48×48 for the Hi-Res mini-map position marker
    minimap_repton: Sprite,
    /// 16 Repton & explosion poses at 192×192
    repton_poses: Vec<Sprite>,
    /// Cracked egg & 3 monster poses at 192×192
    egg_cracked: Sprite,
    monster_stand: Sprite,
    monster_left: Sprite,
    monster_right: Sprite,
    /// Repton 3 bespoke Hi-Res sprites at 192×192 (playfield) and 48×48 (mini-map)
    r3_spirit_1: Sprite,
    r3_spirit_2: Sprite,
    r3_cage: Sprite,
    r3_fungus: Sprite,
    r3_transporter: Sprite,
    r3_skull: Sprite,
    r3_timebomb: Sprite,
    r3_crown: Sprite,
    r3_time_capsule: Sprite,
    r3_wall_mirror: Sprite,
    r3_mm_cage: Sprite,
    r3_mm_fungus: Sprite,
    r3_mm_transporter: Sprite,
    r3_mm_skull: Sprite,
    r3_mm_timebomb: Sprite,
    r3_mm_crown: Sprite,
    r3_mm_time_capsule: Sprite,
    r3_mm_wall_mirror: Sprite,
    /// Illustrated banners scaled cleanly to 2×
    logo_banner: Sprite,
    finished_banner: Sprite,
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
            (
                "assets/sprites/wall_brick_tl.png",
                include_bytes!("../assets/sprites/wall_brick_tl.png"),
            ),
            (
                "assets/sprites/wall_brick_tr.png",
                include_bytes!("../assets/sprites/wall_brick_tr.png"),
            ),
            (
                "assets/sprites/wall_brick_bl.png",
                include_bytes!("../assets/sprites/wall_brick_bl.png"),
            ),
            (
                "assets/sprites/wall_brick_br.png",
                include_bytes!("../assets/sprites/wall_brick_br.png"),
            ),
            (
                "assets/sprites/wall_brick_l.png",
                include_bytes!("../assets/sprites/wall_brick_l.png"),
            ),
            (
                "assets/sprites/wall_brick_r.png",
                include_bytes!("../assets/sprites/wall_brick_r.png"),
            ),
            (
                "assets/sprites/wall_brick_t.png",
                include_bytes!("../assets/sprites/wall_brick_t.png"),
            ),
            (
                "assets/sprites/wall_brick_b.png",
                include_bytes!("../assets/sprites/wall_brick_b.png"),
            ),
            (
                "assets/sprites/wall_brick_center.png",
                include_bytes!("../assets/sprites/wall_brick_center.png"),
            ),
            (
                "assets/sprites/wall_solid_tl.png",
                include_bytes!("../assets/sprites/wall_solid_tl.png"),
            ),
            (
                "assets/sprites/wall_solid_tr.png",
                include_bytes!("../assets/sprites/wall_solid_tr.png"),
            ),
            (
                "assets/sprites/wall_solid_bl.png",
                include_bytes!("../assets/sprites/wall_solid_bl.png"),
            ),
            (
                "assets/sprites/wall_solid_br.png",
                include_bytes!("../assets/sprites/wall_solid_br.png"),
            ),
            (
                "assets/sprites/wall_solid_l.png",
                include_bytes!("../assets/sprites/wall_solid_l.png"),
            ),
            (
                "assets/sprites/wall_solid_r.png",
                include_bytes!("../assets/sprites/wall_solid_r.png"),
            ),
            (
                "assets/sprites/wall_solid_t.png",
                include_bytes!("../assets/sprites/wall_solid_t.png"),
            ),
            (
                "assets/sprites/wall_solid_b.png",
                include_bytes!("../assets/sprites/wall_solid_b.png"),
            ),
            (
                "assets/sprites/wall_solid_center.png",
                include_bytes!("../assets/sprites/wall_solid_center.png"),
            ),
            (
                "assets/sprites/wall_yellow_bricks.png",
                include_bytes!("../assets/sprites/wall_yellow_bricks.png"),
            ),
            (
                "assets/sprites/wall_four_circles.png",
                include_bytes!("../assets/sprites/wall_four_circles.png"),
            ),
            (
                "assets/sprites/wall_two_ovals_v.png",
                include_bytes!("../assets/sprites/wall_two_ovals_v.png"),
            ),
            (
                "assets/sprites/wall_two_ovals_h.png",
                include_bytes!("../assets/sprites/wall_two_ovals_h.png"),
            ),
            (
                "assets/sprites/wall_brick_block.png",
                include_bytes!("../assets/sprites/wall_brick_block.png"),
            ),
            (
                "assets/sprites/safe.png",
                include_bytes!("../assets/sprites/safe.png"),
            ),
            (
                "assets/sprites/earth_1.png",
                include_bytes!("../assets/sprites/earth_1.png"),
            ),
            (
                "assets/sprites/earth_2.png",
                include_bytes!("../assets/sprites/earth_2.png"),
            ),
            (
                "assets/sprites/earth_mesh.png",
                include_bytes!("../assets/sprites/earth_mesh.png"),
            ),
            (
                "assets/sprites/key.png",
                include_bytes!("../assets/sprites/key.png"),
            ),
            (
                "assets/sprites/egg.png",
                include_bytes!("../assets/sprites/egg.png"),
            ),
            (
                "assets/sprites/rock.png",
                include_bytes!("../assets/sprites/rock.png"),
            ),
            (
                "assets/sprites/diamond.png",
                include_bytes!("../assets/sprites/diamond.png"),
            ),
        ];

        // Decode each object PNG once and reuse for both playfield (192px) and mini-map (48px)
        let decoded_objs: Vec<RgbaImage> = raw_objs
            .iter()
            .map(|(p, b)| RgbaImage::load(p, b))
            .collect();
        let minimap_objects: Vec<Sprite> = decoded_objs
            .iter()
            .map(|img| img.scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE).into_sprite())
            .collect();
        let base_walls: Vec<RgbaImage> = decoded_objs[..WALL_COUNT]
            .iter()
            .map(|img| img.scaled(OBJ_PX, OBJ_PX))
            .collect();
        let shared_objects: Vec<Sprite> = decoded_objs[WALL_COUNT..]
            .iter()
            .map(|img| img.scaled(OBJ_PX, OBJ_PX).into_sprite())
            .collect();

        let make_wall_variant = |phys: u8| -> Vec<Sprite> {
            base_walls
                .iter()
                .map(|img| img.tinted_for_level_colour(phys).into_sprite())
                .collect()
        };
        let wall_variants = [
            make_wall_variant(1), // Red
            make_wall_variant(4), // Blue
            make_wall_variant(5), // Magenta
            make_wall_variant(6), // Cyan
        ];

        let raw_repton: [(&str, &[u8]); 16] = [
            (
                "assets/sprites/repton_climb_left.png",
                include_bytes!("../assets/sprites/repton_climb_left.png"),
            ),
            (
                "assets/sprites/repton_climb_right.png",
                include_bytes!("../assets/sprites/repton_climb_right.png"),
            ),
            (
                "assets/sprites/repton_walk_right_1.png",
                include_bytes!("../assets/sprites/repton_walk_right_1.png"),
            ),
            (
                "assets/sprites/repton_walk_right_2.png",
                include_bytes!("../assets/sprites/repton_walk_right_2.png"),
            ),
            (
                "assets/sprites/repton_walk_right_3.png",
                include_bytes!("../assets/sprites/repton_walk_right_3.png"),
            ),
            (
                "assets/sprites/repton_walk_right_4.png",
                include_bytes!("../assets/sprites/repton_walk_right_4.png"),
            ),
            (
                "assets/sprites/repton_walk_left_1.png",
                include_bytes!("../assets/sprites/repton_walk_left_1.png"),
            ),
            (
                "assets/sprites/repton_walk_left_2.png",
                include_bytes!("../assets/sprites/repton_walk_left_2.png"),
            ),
            (
                "assets/sprites/repton_walk_left_3.png",
                include_bytes!("../assets/sprites/repton_walk_left_3.png"),
            ),
            (
                "assets/sprites/repton_walk_left_4.png",
                include_bytes!("../assets/sprites/repton_walk_left_4.png"),
            ),
            (
                "assets/sprites/repton_stand.png",
                include_bytes!("../assets/sprites/repton_stand.png"),
            ),
            (
                "assets/sprites/repton_stand_look_right.png",
                include_bytes!("../assets/sprites/repton_stand_look_right.png"),
            ),
            (
                "assets/sprites/repton_stand_look_left.png",
                include_bytes!("../assets/sprites/repton_stand_look_left.png"),
            ),
            (
                "assets/sprites/explosion_big.png",
                include_bytes!("../assets/sprites/explosion_big.png"),
            ),
            (
                "assets/sprites/explosion_medium.png",
                include_bytes!("../assets/sprites/explosion_medium.png"),
            ),
            (
                "assets/sprites/explosion_small.png",
                include_bytes!("../assets/sprites/explosion_small.png"),
            ),
        ];
        let mut minimap_repton: Option<Sprite> = None;
        let repton_poses: Vec<Sprite> = raw_repton
            .iter()
            .enumerate()
            .map(|(i, (p, b))| {
                let raw = RgbaImage::load(p, b);
                if i == 10 {
                    minimap_repton =
                        Some(raw.scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE).into_sprite());
                }
                raw.scaled(OBJ_PX, OBJ_PX).into_sprite()
            })
            .collect();

        let load_scaled = |path: &str, bytes: &[u8]| {
            RgbaImage::load(path, bytes)
                .scaled(OBJ_PX, OBJ_PX)
                .into_sprite()
        };
        let egg_cracked = load_scaled(
            "assets/sprites/egg_cracked.png",
            include_bytes!("../assets/sprites/egg_cracked.png"),
        );
        let monster_stand = load_scaled(
            "assets/sprites/monster_standing.png",
            include_bytes!("../assets/sprites/monster_standing.png"),
        );
        let monster_left = load_scaled(
            "assets/sprites/monster_left_hand.png",
            include_bytes!("../assets/sprites/monster_left_hand.png"),
        );
        let monster_right = load_scaled(
            "assets/sprites/monster_right_hand.png",
            include_bytes!("../assets/sprites/monster_right_hand.png"),
        );

        let logo_raw = RgbaImage::load(
            "assets/screens/repton_logo.png",
            include_bytes!("../assets/screens/repton_logo.png"),
        );
        let logo_banner = logo_raw
            .scaled(logo_raw.w * HIRES_SCALE, logo_raw.h * HIRES_SCALE)
            .into_sprite();
        let finished_raw = RgbaImage::load(
            "assets/screens/repton_finished.png",
            include_bytes!("../assets/screens/repton_finished.png"),
        );
        let finished_banner = finished_raw
            .scaled(finished_raw.w * HIRES_SCALE, finished_raw.h * HIRES_SCALE)
            .into_sprite();

        let load_r3_pair = |path: &str, bytes: &[u8]| -> (Sprite, Sprite) {
            let img = RgbaImage::load(path, bytes);
            let mm = img.scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE).into_sprite();
            let pf = img.scaled(OBJ_PX, OBJ_PX).into_sprite();
            (pf, mm)
        };
        let (r3_spirit_1, _) = load_r3_pair(
            "assets/sprites/r3_spirit_1.png",
            include_bytes!("../assets/sprites/r3_spirit_1.png"),
        );
        let (r3_spirit_2, _) = load_r3_pair(
            "assets/sprites/r3_spirit_2.png",
            include_bytes!("../assets/sprites/r3_spirit_2.png"),
        );
        let (r3_cage, r3_mm_cage) = load_r3_pair(
            "assets/sprites/r3_cage.png",
            include_bytes!("../assets/sprites/r3_cage.png"),
        );
        let (r3_fungus, r3_mm_fungus) = load_r3_pair(
            "assets/sprites/r3_fungus.png",
            include_bytes!("../assets/sprites/r3_fungus.png"),
        );
        let (r3_transporter, r3_mm_transporter) = load_r3_pair(
            "assets/sprites/r3_transporter.png",
            include_bytes!("../assets/sprites/r3_transporter.png"),
        );
        let (r3_skull, r3_mm_skull) = load_r3_pair(
            "assets/sprites/r3_skull.png",
            include_bytes!("../assets/sprites/r3_skull.png"),
        );
        let (r3_timebomb, r3_mm_timebomb) = load_r3_pair(
            "assets/sprites/r3_timebomb.png",
            include_bytes!("../assets/sprites/r3_timebomb.png"),
        );
        let (r3_crown, r3_mm_crown) = load_r3_pair(
            "assets/sprites/r3_crown.png",
            include_bytes!("../assets/sprites/r3_crown.png"),
        );
        let (r3_time_capsule, r3_mm_time_capsule) = load_r3_pair(
            "assets/sprites/r3_time_capsule.png",
            include_bytes!("../assets/sprites/r3_time_capsule.png"),
        );
        let (r3_wall_mirror, r3_mm_wall_mirror) = load_r3_pair(
            "assets/sprites/r3_wall_mirror.png",
            include_bytes!("../assets/sprites/r3_wall_mirror.png"),
        );

        Self {
            wall_variants,
            shared_objects,
            minimap_objects,
            minimap_repton: minimap_repton.expect("repton_stand sprite"),
            repton_poses,
            egg_cracked,
            monster_stand,
            monster_left,
            monster_right,
            r3_spirit_1,
            r3_spirit_2,
            r3_cage,
            r3_fungus,
            r3_transporter,
            r3_skull,
            r3_timebomb,
            r3_crown,
            r3_time_capsule,
            r3_wall_mirror,
            r3_mm_cage,
            r3_mm_fungus,
            r3_mm_transporter,
            r3_mm_skull,
            r3_mm_timebomb,
            r3_mm_crown,
            r3_mm_time_capsule,
            r3_mm_wall_mirror,
            logo_banner,
            finished_banner,
            font: MacFontRenderer::new(),
        }
    }

    #[inline]
    fn object_sprite(&self, variant: usize, obj: usize) -> &Sprite {
        if obj < WALL_COUNT {
            &self.wall_variants[variant][obj]
        } else {
            &self.shared_objects[obj - WALL_COUNT]
        }
    }

    fn variant_for_colour(phys: u8) -> usize {
        match phys {
            4 => 1,
            5 => 2,
            6 => 3,
            _ => 0,
        }
    }

    fn r3_object_sprite(&self, variant: usize, obj: u8) -> Option<&Sprite> {
        match obj {
            r3_obj::ROCK => Some(self.object_sprite(variant, 0x1D)),
            r3_obj::DIAMOND => Some(self.object_sprite(variant, 0x1E)),
            r3_obj::GROUND1 => Some(self.object_sprite(variant, 0x18)),
            r3_obj::GROUND2 => Some(self.object_sprite(variant, 0x19)),
            r3_obj::TIME_CAPSULE => Some(&self.r3_time_capsule),
            r3_obj::SKULL => Some(&self.r3_skull),
            r3_obj::EMPTY => None,
            r3_obj::WALL => Some(self.object_sprite(variant, 0x08)),
            r3_obj::WALL_WEST => Some(self.object_sprite(variant, 0x04)),
            r3_obj::WALL_EAST => Some(self.object_sprite(variant, 0x05)),
            r3_obj::WALL_NORTH => Some(self.object_sprite(variant, 0x06)),
            r3_obj::WALL_SOUTH => Some(self.object_sprite(variant, 0x07)),
            r3_obj::WALL_NW => Some(self.object_sprite(variant, 0x00)),
            r3_obj::WALL_NE => Some(self.object_sprite(variant, 0x01)),
            r3_obj::WALL_SW => Some(self.object_sprite(variant, 0x02)),
            r3_obj::WALL_SE => Some(self.object_sprite(variant, 0x03)),
            r3_obj::FILLED_WALL => Some(self.object_sprite(variant, 0x11)),
            r3_obj::FILLED_NW => Some(self.object_sprite(variant, 0x09)),
            r3_obj::FILLED_NE => Some(self.object_sprite(variant, 0x0A)),
            r3_obj::FILLED_SW => Some(self.object_sprite(variant, 0x0B)),
            r3_obj::FILLED_SE => Some(self.object_sprite(variant, 0x0C)),
            r3_obj::WALL_MIRROR => Some(&self.r3_wall_mirror),
            r3_obj::SAFE => Some(self.object_sprite(variant, 0x17)),
            r3_obj::CAGE => Some(&self.r3_cage),
            r3_obj::EGG => Some(self.object_sprite(variant, 0x1C)),
            r3_obj::KEY => Some(self.object_sprite(variant, 0x1B)),
            r3_obj::FUNGUS => Some(&self.r3_fungus),
            r3_obj::TIMEBOMB => Some(&self.r3_timebomb),
            r3_obj::TRANSPORTER => Some(&self.r3_transporter),
            r3_obj::CROWN => Some(&self.r3_crown),
            _ => None,
        }
    }

    fn r3_minimap_sprite(&self, obj: u8) -> Option<&Sprite> {
        match obj {
            r3_obj::ROCK => Some(&self.minimap_objects[0x1D]),
            r3_obj::DIAMOND => Some(&self.minimap_objects[0x1E]),
            r3_obj::GROUND1 => Some(&self.minimap_objects[0x18]),
            r3_obj::GROUND2 => Some(&self.minimap_objects[0x19]),
            r3_obj::TIME_CAPSULE => Some(&self.r3_mm_time_capsule),
            r3_obj::SKULL => Some(&self.r3_mm_skull),
            r3_obj::EMPTY => None,
            r3_obj::WALL..=r3_obj::WALL_SE => Some(&self.minimap_objects[0x08]),
            r3_obj::FILLED_WALL..=r3_obj::FILLED_SE => Some(&self.minimap_objects[0x11]),
            r3_obj::WALL_MIRROR => Some(&self.r3_mm_wall_mirror),
            r3_obj::SAFE => Some(&self.minimap_objects[0x17]),
            r3_obj::CAGE => Some(&self.r3_mm_cage),
            r3_obj::EGG => Some(&self.minimap_objects[0x1C]),
            r3_obj::KEY => Some(&self.minimap_objects[0x1B]),
            r3_obj::FUNGUS => Some(&self.r3_mm_fungus),
            r3_obj::TIMEBOMB => Some(&self.r3_mm_timebomb),
            r3_obj::TRANSPORTER => Some(&self.r3_mm_transporter),
            r3_obj::CROWN => Some(&self.r3_mm_crown),
            _ => None,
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
                let keep = (passes_left as u32 * 18).min(255);
                for px in fb[..HIRES_W * HIRES_GAME_H].iter_mut() {
                    let r = (((*px >> 16) & 0xFF) * keep) / 255;
                    let g = (((*px >> 8) & 0xFF) * keep) / 255;
                    let b = ((*px & 0xFF) * keep) / 255;
                    *px = (r << 16) | (g << 8) | b;
                }
            }
            GameMode::MiniMap => self.render_minimap(game, fb),
            GameMode::PasswordEntry => self.render_password(game, fb),
            GameMode::HighScoreEntry => self.render_high_score_entry(game, fb),
            GameMode::HighScoreTable => self.render_high_score_table(game, fb),
            GameMode::Completed => self.render_completed(game, fb),
        }
    }

    /// Draw native macOS CoreText text using logical `960 × 768` coordinates,
    /// rasterized natively at 2× Retina resolution (`1920 × 1536`).
    fn draw_text_2x(
        &mut self,
        fb: &mut [u32],
        x: isize,
        y: isize,
        text: &str,
        mut style: TextStyle,
    ) {
        style.size *= HIRES_SCALE as f32;
        self.font.draw_text(
            fb,
            (HIRES_W, HIRES_GAME_H),
            (x * HIRES_SCALE as isize, y * HIRES_SCALE as isize),
            text,
            style,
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
        let margin = VIEW_X0 as usize;
        for y in 0..HIRES_GAME_H {
            let row = &mut fb[y * HIRES_W..(y + 1) * HIRES_W];
            row[..margin].fill(0x000E_111A);
            row[margin + PLAYFIELD_PX..HIRES_W].fill(0x000E_111A);
        }
        Self::fill_rect(fb, 94, 0, 2, GAME_H, 0x003A_4258);
        Self::fill_rect(fb, 96 + 768, 0, 2, GAME_H, 0x003A_4258);

        let bg = if game.is_flashing_white() {
            0x00F2_F5FF
        } else {
            0x0014_1B2D
        };
        Self::fill_rect(fb, 96, 0, 768, GAME_H, bg);

        let (vx_u8, vy_u8) = game.view_pos();
        let vx = (vx_u8 as i8) as isize;
        let vy = (vy_u8 as i8) as isize;
        let clip = ClipRect {
            x0: VIEW_X0,
            y0: 0,
            x1: VIEW_X0 + PLAYFIELD_PX as isize,
            y1: (visible_rows.min(32) as isize) * TILE_PX,
        };

        let map = game.map_objects();
        let is_r3 = game.is_repton3();
        let var_idx = Self::variant_for_colour(game.current_wall_colour());

        let ox_min = vx.div_euclid(4) - 1;
        let ox_max = (vx + 31).div_euclid(4) + 1;
        let oy_min = vy.div_euclid(4) - 1;
        let oy_max = (vy + 31).div_euclid(4) + 1;

        for oy in oy_min..=oy_max {
            for ox in ox_min..=ox_max {
                let sx = VIEW_X0 + (ox * 4 - vx) * TILE_PX;
                let sy = (oy * 4 - vy) * TILE_PX;
                if is_r3 {
                    let obj = if (0..32).contains(&ox) && (0..32).contains(&oy) {
                        map[(oy as usize) * 32 + (ox as usize)]
                    } else {
                        r3_obj::WALL
                    };
                    if let Some(sp) = self.r3_object_sprite(var_idx, obj) {
                        sp.blit_clipped(fb, sx, sy, clip);
                    }
                } else {
                    let obj = if (0..32).contains(&ox) && (0..32).contains(&oy) {
                        map[(oy as usize) * 32 + (ox as usize)]
                    } else {
                        0x16
                    };
                    if obj >= 31 {
                        continue;
                    }
                    self.object_sprite(var_idx, obj as usize)
                        .blit_clipped(fb, sx, sy, clip);
                }
            }
        }

        let monster_hand_right = (game.main_loop_counter() & 0x08) != 0;
        let hatch_done = if is_r3 { 96 } else { 128 };
        for (mx, my, wait) in game.active_monsters() {
            let sx = VIEW_X0 + ((mx.wrapping_sub(vx_u8) as i8) as isize) * TILE_PX;
            let sy = ((my.wrapping_sub(vy_u8) as i8) as isize) * TILE_PX;
            let sprite = if wait < 64 {
                &self.egg_cracked
            } else if wait < hatch_done {
                &self.monster_stand
            } else if monster_hand_right {
                &self.monster_right
            } else {
                &self.monster_left
            };
            sprite.blit_clipped(fb, sx, sy, clip);
        }

        if is_r3 {
            for (spx, spy, frame) in game.active_spirits() {
                let sx = VIEW_X0 + ((spx.wrapping_sub(vx_u8) as i8) as isize) * TILE_PX;
                let sy = ((spy.wrapping_sub(vy_u8) as i8) as isize) * TILE_PX;
                let sp = if (frame & 1) == 0 {
                    &self.r3_spirit_1
                } else {
                    &self.r3_spirit_2
                };
                sp.blit_clipped(fb, sx, sy, clip);
            }
        }

        let hide_repton = matches!(game.mode, GameMode::Dying { step, .. } if step >= 6);
        if !hide_repton {
            let pose = game.repton_pose() & 15;
            let rx = VIEW_X0 + 14 * TILE_PX;
            let ry = 14 * TILE_PX;
            self.repton_poses[pose].blit_clipped(fb, rx, ry, clip);
        }
    }

    fn render_status(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        let hw = HIRES_W as isize;
        let hh = HIRES_GAME_H as isize;
        self.fill_backdrop_gradient(fb, [18, 28, 52], [10, 14, 26]);

        let brick = self.object_sprite(0, 0x16);
        let left_clip = ClipRect {
            x0: 0,
            y0: 0,
            x1: 52 * s,
            y1: hh,
        };
        let right_clip = ClipRect {
            x0: hw - 52 * s,
            y0: 0,
            x1: hw,
            y1: hh,
        };
        for row in 0..8usize {
            let y = (row * OBJ_PX) as isize;
            brick.blit_clipped(fb, -44 * s, y, left_clip);
            brick.blit_clipped(fb, hw - 52 * s, y, right_clip);
        }

        self.logo_banner.blit_clipped(fb, 96 * s, 14 * s, FULL_CLIP);
        self.repton_poses[10].blit_clipped(fb, 108 * s, 280 * s, FULL_CLIP);
        self.object_sprite(0, 0x1E)
            .blit_clipped(fb, 108 * s, 410 * s, FULL_CLIP);
        self.object_sprite(0, 0x1D)
            .blit_clipped(fb, 756 * s, 280 * s, FULL_CLIP);
        self.monster_left
            .blit_clipped(fb, 756 * s, 410 * s, FULL_CLIP);

        let subtitle = if game.is_repton3() {
            let p = &game.packs[game.pack_idx];
            format!("Repton +  •  {} — {}", p.collection().full_name(), p.name())
        } else {
            "Repton +  •  Repton 1 (Superior Software)".to_string()
        };
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            216,
            &subtitle,
            TextStyle {
                size: 23.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );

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
            (
                "Sound",
                if game.sound_on { "On" } else { "Off" }.to_string(),
                "(S / Q)",
            ),
            (
                "Music",
                if game.music_on { "On" } else { "Off" }.to_string(),
                "(D / W)",
            ),
            ("Password", game.current_password(game.level).to_string(), ""),
        ];

        let label_st = TextStyle {
            size: 21.0,
            bold: false,
            rgb: 0x008A_E898,
            align: TextAlign::Right,
            shadow: true,
        };
        let val_st = TextStyle {
            size: 21.0,
            bold: true,
            rgb: 0x00FF_F4D0,
            align: TextAlign::Left,
            shadow: true,
        };
        let hint_st = TextStyle {
            size: 16.0,
            bold: false,
            rgb: 0x0094_A6C8,
            align: TextAlign::Right,
            shadow: false,
        };

        for (i, (label, val, hint)) in rows.iter().enumerate() {
            let y = 266 + (i as isize) * 35;
            self.draw_text_2x(fb, 420, y, &format!("{} :", label), label_st);
            self.draw_text_2x(fb, 442, y, val, val_st);
            if !hint.is_empty() {
                self.draw_text_2x(fb, 708, y + 2, hint, hint_st);
            }
        }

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
                WIN_W as isize / 2,
                610 + (i as isize) * 34,
                text,
                TextStyle {
                    size: 21.0,
                    bold: i == 2,
                    rgb: *col,
                    align: TextAlign::Center,
                    shadow: true,
                },
            );
        }
    }

    fn render_minimap(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let mm_tile = 24 * HIRES_SCALE;
        let clip = ClipRect {
            x0: VIEW_X0,
            y0: 0,
            x1: VIEW_X0 + PLAYFIELD_PX as isize,
            y1: HIRES_GAME_H as isize,
        };
        Self::fill_rect(fb, 0, 0, WIN_W, GAME_H, 0x000E_111A);
        Self::fill_rect(fb, 96, 0, 768, GAME_H, 0x0010_1828);
        let map = game.map_objects();
        let is_r3 = game.is_repton3();
        for y in 0..32usize {
            for x in 0..32usize {
                let obj = map[y * 32 + x];
                if is_r3 {
                    if let Some(sp) = self.r3_minimap_sprite(obj) {
                        sp.blit_clipped(
                            fb,
                            VIEW_X0 + (x * mm_tile) as isize,
                            (y * mm_tile) as isize,
                            clip,
                        );
                    }
                } else if (obj as usize) < 31 {
                    self.minimap_objects[obj as usize].blit_clipped(
                        fb,
                        VIEW_X0 + (x * mm_tile) as isize,
                        (y * mm_tile) as isize,
                        clip,
                    );
                }
            }
        }

        // Pulsing current position marker (Repton icon + glowing reticle)
        let (rx, ry) = game.repton_map_pos();
        let blink = (game.main_loop_counter() & 0x10) == 0;
        let mx = VIEW_X0 + (rx * mm_tile) as isize;
        let my = (ry * mm_tile) as isize;
        let lx = 96 + rx * 24;
        let ly = ry * 24;
        let bg_col = if blink { 0x0024_3C5A } else { 0x0018_283E };
        Self::fill_rect(fb, lx, ly, 24, 24, bg_col);
        self.minimap_repton.blit_clipped(fb, mx, my, clip);
        let ring_col = if blink { 0x00FF_E848 } else { 0x0052_F0FF };
        Self::stroke_rect(
            fb,
            lx.saturating_sub(2),
            ly.saturating_sub(2),
            28,
            28,
            ring_col,
        );
        if blink {
            Self::stroke_rect(
                fb,
                lx.saturating_sub(4),
                ly.saturating_sub(4),
                32,
                32,
                0x00FF_FFFF,
            );
        }

        let title = format!("MAP {}", (b'A' + game.level as u8) as char);
        self.draw_text_2x(
            fb,
            48,
            340,
            &title,
            TextStyle {
                size: 18.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );
        self.draw_text_2x(
            fb,
            WIN_W as isize - 48,
            340,
            "SPACE",
            TextStyle {
                size: 16.0,
                bold: true,
                rgb: 0x00A8_C2E8,
                align: TextAlign::Center,
                shadow: true,
            },
        );
    }

    /// Draw a crisp filled right-pointing Play triangle icon inside logical `(x0, y0, w, h)`.
    fn draw_play_triangle(fb: &mut [u32], x0: usize, y0: usize, w: usize, h: usize, col: u32) {
        let px0 = x0 * HIRES_SCALE;
        let py0 = y0 * HIRES_SCALE;
        let pw = w * HIRES_SCALE;
        let ph = h * HIRES_SCALE;
        let mid = ph as f32 * 0.5;
        for dy in 0..ph {
            let y = py0 + dy;
            if y >= HIRES_GAME_H {
                break;
            }
            let dist = ((dy as f32 + 0.5) - mid).abs();
            let frac = (1.0 - dist / mid.max(1.0)).clamp(0.0, 1.0);
            let span = (frac * pw as f32).round() as usize;
            if span > 0 {
                let rx1 = (px0 + span).min(HIRES_W);
                fb[y * HIRES_W + px0..y * HIRES_W + rx1].fill(col);
            }
        }
    }

    fn render_password(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        self.fill_backdrop_gradient(fb, [18, 28, 52], [10, 14, 26]);

        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            18,
            "Games, Packs & Level Select",
            TextStyle {
                size: 25.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );

        // Row 1: Game / Collection Tab Bar (y = 66..98, x = 104..856 — matches game.collection_tab_at)
        let collections = game.available_collections();
        let active_col = game.browsing_pack().collection();
        if collections.len() > 1 {
            let total_w = 752usize;
            let gap = 8usize;
            let count = collections.len();
            let tab_w = (total_w - gap * (count - 1)) / count;
            for (idx, &col) in collections.iter().enumerate() {
                let tx = 104 + idx * (tab_w + gap);
                let active = col == active_col;
                let hovered = game.hovered_collection_tab == Some(col);
                let bg = if active {
                    0x002D_548A
                } else if hovered {
                    0x001E_345A
                } else {
                    0x0013_1E34
                };
                let border = if active {
                    0x00FF_E252
                } else if hovered {
                    0x0078_F0A0
                } else {
                    0x003D_5075
                };
                Self::fill_rect(fb, tx, 66, tab_w, 32, bg);
                Self::stroke_rect(fb, tx, 66, tab_w, 32, border);
                self.draw_text_2x(
                    fb,
                    (tx + tab_w / 2) as isize,
                    72,
                    col.short_label(),
                    TextStyle {
                        size: 15.5,
                        bold: active || hovered,
                        rgb: if active {
                            0x00FF_F4B8
                        } else if hovered {
                            0x00FF_FFFF
                        } else {
                            0x00A8_BCE0
                        },
                        align: TextAlign::Center,
                        shadow: active,
                    },
                );
            }
        }

        // Row 2: Pack / Chapter Tab Bar within the selected collection (y = 106..138 — matches game.pack_tab_at)
        let sub_packs = game.packs_in_collection(active_col);
        if sub_packs.len() > 1 {
            let count = sub_packs.len().min(6);
            let total_w = 752usize;
            let gap = 8usize;
            let tab_w = (total_w - gap * (count - 1)) / count;
            for (i, &pidx) in sub_packs.iter().take(count).enumerate() {
                let pack = &game.packs[pidx];
                let tx = 104 + i * (tab_w + gap);
                let active = pidx == game.browsing_pack_idx;
                let hovered = game.hovered_pack_tab == Some(pidx);
                let bg = if active {
                    0x001F_6B44
                } else if hovered {
                    0x001E_345A
                } else {
                    0x0011_1A2E
                };
                let border = if active {
                    0x0078_F0A0
                } else if hovered {
                    0x00A0_D0FF
                } else {
                    0x0036_486A
                };
                Self::fill_rect(fb, tx, 106, tab_w, 32, bg);
                Self::stroke_rect(fb, tx, 106, tab_w, 32, border);
                self.draw_text_2x(
                    fb,
                    (tx + tab_w / 2) as isize,
                    112,
                    pack.name(),
                    TextStyle {
                        size: 16.0,
                        bold: active || hovered,
                        rgb: if active {
                            0x00FF_FFFF
                        } else if hovered {
                            0x00E8_F4FF
                        } else {
                            0x0098_AECB
                        },
                        align: TextAlign::Center,
                        shadow: active,
                    },
                );
            }
        } else {
            // Single-pack collection (e.g. Repton 1)
            Self::fill_rect(fb, 104, 106, 752, 32, 0x0013_223C);
            Self::stroke_rect(fb, 104, 106, 752, 32, 0x003D_527A);
            self.draw_text_2x(
                fb,
                WIN_W as isize / 2,
                112,
                game.browsing_pack().subtitle(),
                TextStyle {
                    size: 16.0,
                    bold: true,
                    rgb: 0x00B8_D0F0,
                    align: TextAlign::Center,
                    shadow: false,
                },
            );
        }

        // Manual password input bar
        Self::fill_rect(fb, 104, 150, 752, 46, 0x0010_182A);
        let box_border = if game.password_error {
            0x00FF_6054
        } else {
            0x005A_7EB8
        };
        Self::stroke_rect(fb, 104, 150, 752, 46, box_border);

        self.draw_text_2x(
            fb,
            124,
            162,
            "Enter password:",
            TextStyle {
                size: 18.0,
                bold: false,
                rgb: 0x0094_A8CC,
                align: TextAlign::Left,
                shadow: false,
            },
        );
        let display = format!("{}_", game.text_buf);
        self.draw_text_2x(
            fb,
            296,
            160,
            &display,
            TextStyle {
                size: 21.0,
                bold: true,
                rgb: 0x00FF_FFFF,
                align: TextAlign::Left,
                shadow: true,
            },
        );
        if game.password_error {
            self.draw_text_2x(
                fb,
                840,
                163,
                "Not recognised",
                TextStyle {
                    size: 16.0,
                    bold: true,
                    rgb: 0x00FF_6858,
                    align: TextAlign::Right,
                    shadow: false,
                },
            );
        }

        // Levels & Discovered Passwords card for the selected pack
        Self::fill_rect(fb, 96, 208, 768, 496, 0x0016_2036);
        Self::stroke_rect(fb, 96, 208, 768, 496, 0x0046_5A82);

        let pack = game.browsing_pack();
        let pid = pack.id();
        let num_levels = pack.num_levels();
        let header_str = format!("{} — {}", pack.name(), pack.subtitle());
        self.draw_text_2x(
            fb,
            124,
            220,
            &header_str,
            TextStyle {
                size: 16.0,
                bold: true,
                rgb: 0x00A8_BCE0,
                align: TextAlign::Left,
                shadow: false,
            },
        );

        let next_lvl = game.progress.first_uncompleted_unlocked_in(pid, num_levels);
        for lvl in 0..num_levels {
            let row_y = 252 + lvl * 37;
            let unlocked = game.progress.is_unlocked_in(pid, lvl, num_levels);
            let completed = game.progress.is_completed_in(pid, lvl, num_levels);
            let hovered = game.hovered_password_row == Some(lvl);
            let selected = lvl == game.selected_level;

            if hovered && unlocked {
                Self::fill_rect(fb, 108, row_y, 744, 32, 0x002B_4474);
                Self::stroke_rect(fb, 108, row_y, 744, 32, 0x0078_F0A0);
            } else if selected && unlocked {
                Self::fill_rect(fb, 108, row_y, 744, 32, 0x0020_3254);
                Self::stroke_rect(fb, 108, row_y, 744, 32, 0x00FF_E252);
            }

            let letter = (b'A' + lvl as u8) as char;
            let screen_col = if hovered || selected {
                0x00FF_E858
            } else if unlocked {
                0x00F0_F4FF
            } else {
                0x0064_7492
            };
            self.draw_text_2x(
                fb,
                128,
                row_y as isize + 4,
                &format!("Screen {}", letter),
                TextStyle {
                    size: 18.0,
                    bold: hovered || selected || unlocked,
                    rgb: screen_col,
                    align: TextAlign::Left,
                    shadow: hovered || selected,
                },
            );

            let (badge, badge_col) = if completed {
                ("DONE", 0x0078_E890)
            } else if unlocked && lvl == next_lvl {
                ("NEXT", 0x00FF_D848)
            } else if unlocked {
                ("OPEN", 0x006E_D8FF)
            } else {
                ("LOCKED", 0x0058_6682)
            };
            self.draw_text_2x(
                fb,
                318,
                row_y as isize + 4,
                badge,
                TextStyle {
                    size: 16.0,
                    bold: true,
                    rgb: badge_col,
                    align: TextAlign::Center,
                    shadow: false,
                },
            );

            let password = game.password_for_pack(game.browsing_pack_idx, lvl);
            let (pw_text, pw_col) = if unlocked {
                (
                    password,
                    if hovered || selected {
                        0x00FF_FFFF
                    } else {
                        0x00D8_E4F8
                    },
                )
            } else {
                ("••••••••", 0x004E_5C76)
            };
            self.draw_text_2x(
                fb,
                404,
                row_y as isize + 4,
                pw_text,
                TextStyle {
                    size: 18.0,
                    bold: hovered || selected,
                    rgb: pw_col,
                    align: TextAlign::Left,
                    shadow: hovered || selected,
                },
            );

            // Clickable Play (▶) icon button on every unlocked row
            if unlocked {
                let pill_bg = if hovered {
                    0x002E_B85C
                } else if selected {
                    0x0024_8C4A
                } else {
                    0x001D_683A
                };
                let pill_border = if hovered { 0x00FF_FFFF } else { 0x0068_E890 };
                Self::fill_rect(fb, 768, row_y + 3, 72, 26, pill_bg);
                Self::stroke_rect(fb, 768, row_y + 3, 72, 26, pill_border);
                Self::draw_play_triangle(fb, 797, row_y + 8, 15, 16, 0x00FF_FFFF);
            }
        }

        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            718,
            "Click a Pack tab or use Left/Right arrows  •  ESC or F4 to go back",
            TextStyle {
                size: 16.0,
                bold: true,
                rgb: 0x00B8_C8E4,
                align: TextAlign::Center,
                shadow: true,
            },
        );
    }

    fn render_high_score_entry(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        self.fill_backdrop_gradient(fb, [18, 28, 52], [10, 14, 26]);
        self.logo_banner.blit_clipped(fb, 96 * s, 36 * s, FULL_CLIP);

        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            300,
            "Congratulations! Enter your name:",
            TextStyle {
                size: 28.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );

        Self::fill_rect(fb, 220, 370, 520, 64, 0x0010_182A);
        Self::stroke_rect(fb, 220, 370, 520, 64, 0x0082_E898);

        let display = format!("{}_", game.text_buf);
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            384,
            &display,
            TextStyle {
                size: 28.0,
                bold: true,
                rgb: 0x00FF_FFFF,
                align: TextAlign::Center,
                shadow: true,
            },
        );
    }

    fn render_high_score_table(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        self.fill_backdrop_gradient(fb, [18, 28, 52], [10, 14, 26]);
        self.logo_banner.blit_clipped(fb, 96 * s, 16 * s, FULL_CLIP);

        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            218,
            "By Superior Software — High Scores",
            TextStyle {
                size: 22.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );

        Self::fill_rect(fb, 180, 260, 600, 368, 0x0016_2036);
        Self::stroke_rect(fb, 180, 260, 600, 368, 0x0046_5A82);

        let rank_st = TextStyle {
            size: 22.0,
            bold: true,
            rgb: 0x00FF_E252,
            align: TextAlign::Left,
            shadow: true,
        };
        let score_st = TextStyle {
            size: 22.0,
            bold: true,
            rgb: 0x008A_E898,
            align: TextAlign::Right,
            shadow: true,
        };
        let name_st = TextStyle {
            size: 22.0,
            bold: false,
            rgb: 0x00F0_F4FF,
            align: TextAlign::Left,
            shadow: true,
        };

        for (i, (sc, name)) in game.high_scores_list().into_iter().take(8).enumerate() {
            let y = 276 + (i as isize) * 42;
            self.draw_text_2x(fb, 212, y, &format!("{}.", i + 1), rank_st);
            self.draw_text_2x(fb, 350, y, &format!("{}", sc), score_st);
            self.draw_text_2x(fb, 384, y, name, name_st);
        }

        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            646,
            &format!("Last Score : {}", game.score),
            TextStyle {
                size: 22.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            694,
            "Press SPACE BAR to play",
            TextStyle {
                size: 24.0,
                bold: true,
                rgb: 0x00FF_FFFF,
                align: TextAlign::Center,
                shadow: true,
            },
        );
    }

    fn render_completed(&mut self, game: &ReptonGame, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        self.fill_backdrop_gradient(fb, [20, 32, 62], [10, 14, 28]);
        self.finished_banner
            .blit_clipped(fb, 96 * s, 80 * s, FULL_CLIP);

        self.repton_poses[10].blit_clipped(fb, 432 * s, 290 * s, FULL_CLIP);
        self.object_sprite(0, 0x1E)
            .blit_clipped(fb, 280 * s, 290 * s, FULL_CLIP);
        self.object_sprite(0, 0x1E)
            .blit_clipped(fb, 584 * s, 290 * s, FULL_CLIP);

        let msg = if game.started_on_level == 0 {
            "Amazing! Now try again."
        } else {
            "Well done. Now do that from the very start of screen one."
        };
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            450,
            msg,
            TextStyle {
                size: 26.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            620,
            "Press SPACE to continue",
            TextStyle {
                size: 24.0,
                bold: true,
                rgb: 0x00FF_FFFF,
                align: TextAlign::Center,
                shadow: true,
            },
        );
    }

    fn draw_overlay_banner(&mut self, fb: &mut [u32], text: &str, color: u32) {
        Self::fill_rect(fb, 280, 332, 400, 96, 0x0014_1828);
        Self::stroke_rect(fb, 280, 332, 400, 96, color);
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            358,
            text,
            TextStyle {
                size: 34.0,
                bold: true,
                rgb: color,
                align: TextAlign::Center,
                shadow: true,
            },
        );
    }
}
