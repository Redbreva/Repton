//! 2× Retina Hi-Res renderer (`1920 × 1664`) for BBC Micro Repton 2.
//!
//! Reuses the shared 128×128 Hi-Res sprites from `assets/sprites/`, renders the 42 authentic
//! jigsaw puzzle pieces from `repton2.bin` onto gleaming golden tiles (so the "REPTON 2 IS ENDED"
//! picture is legible on Screen A in Hi-Res mode too!), renders glowing meteors, and draws a
//! rich Global Progress Status Screen showing all 5 world counters across all 16 screens.

use bbc_repton::mac_font::{MacFontRenderer, TextAlign, TextStyle};
use bbc_repton::video::{GAME_H, WIN_H, WIN_W};

use super::data::{lookup_subtile_bytes, r2_obj};
use super::world::{R2Mode, Repton2Game};

pub const HIRES_SCALE: usize = 2;
pub const HIRES_W: usize = WIN_W * HIRES_SCALE;
pub const HIRES_GAME_H: usize = GAME_H * HIRES_SCALE;
pub const HIRES_H: usize = WIN_H * HIRES_SCALE;

const VIEW_X0: isize = 96 * HIRES_SCALE as isize;
const PLAYFIELD_PX: usize = 768 * HIRES_SCALE;
const OBJ_PX: usize = 96 * HIRES_SCALE;
const TILE_PX: isize = 24 * HIRES_SCALE as isize;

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
struct Sprite {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Sprite {
    fn from_png_scaled(bytes: &[u8], dst_w: usize, dst_h: usize) -> Self {
        let mut decoder = png::Decoder::new(bytes);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().expect("valid PNG");
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).expect("PNG frame");
        let w = info.width as usize;
        let h = info.height as usize;
        let mut src = Vec::with_capacity(w * h);
        match info.color_type {
            png::ColorType::Rgba => {
                let (chunks, _) = buf[..w * h * 4].as_chunks::<4>();
                src.extend_from_slice(chunks);
            }
            png::ColorType::Rgb => {
                let (chunks, _) = buf[..w * h * 3].as_chunks::<3>();
                for &[r, g, b] in chunks {
                    src.push([r, g, b, 255]);
                }
            }
            _ => panic!("unsupported PNG format"),
        }
        let mut px = Vec::with_capacity(dst_w * dst_h);
        let sx = w as f64 / dst_w.max(1) as f64;
        let sy = h as f64 / dst_h.max(1) as f64;
        for y in 0..dst_h {
            let y0 = ((y as f64 * sy) as usize).min(h - 1);
            for x in 0..dst_w {
                let x0 = ((x as f64 * sx) as usize).min(w - 1);
                px.push(src[y0 * w + x0]);
            }
        }
        Self {
            w: dst_w,
            h: dst_h,
            px,
        }
    }

    fn blit_clipped(&self, fb: &mut [u32], dx0: isize, dy0: isize, clip: ClipRect) {
        let x_start = dx0.max(clip.x0);
        let y_start = dy0.max(clip.y0);
        let x_end = (dx0 + self.w as isize).min(clip.x1);
        let y_end = (dy0 + self.h as isize).min(clip.y1);
        if x_start >= x_end || y_start >= y_end {
            return;
        }
        for y in y_start..y_end {
            let sy = (y - dy0) as usize;
            let dst_row = (y as usize) * HIRES_W;
            let src_row = sy * self.w;
            for x in x_start..x_end {
                let p = self.px[src_row + (x - dx0) as usize];
                let a = p[3] as u32;
                if a == 0 {
                    continue;
                }
                let dst_idx = dst_row + x as usize;
                if a == 255 {
                    fb[dst_idx] = ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | (p[2] as u32);
                } else {
                    let inv = 255 - a;
                    let dst = fb[dst_idx];
                    let r = ((p[0] as u32 * a + ((dst >> 16) & 0xFF) * inv) / 255).min(255);
                    let g = ((p[1] as u32 * a + ((dst >> 8) & 0xFF) * inv) / 255).min(255);
                    let b = ((p[2] as u32 * a + (dst & 0xFF) * inv) / 255).min(255);
                    fb[dst_idx] = (r << 16) | (g << 8) | b;
                }
            }
        }
    }
}

pub struct R2HiResRenderer {
    earth1: Sprite,
    earth2: Sprite,
    earth3: Sprite,
    diamond: Sprite,
    key: Sprite,
    skull: Sprite,
    transporter: Sprite,
    cage: Sprite,
    safe: Sprite,
    rock: Sprite,
    egg: Sprite,
    wall: Sprite,
    wall_solid: Sprite,
    wall_yellow: Sprite,
    crown: Sprite,
    time_capsule: Sprite,
    repton_stand: Sprite,
    repton_left: Sprite,
    repton_right: Sprite,
    repton_climb: Sprite,
    explosion: Sprite,
    egg_cracked: Sprite,
    monster_l: Sprite,
    monster_r: Sprite,
    spirit1: Sprite,
    spirit2: Sprite,
    // 48×48 Hi-Res mini-map sprites (matching Repton+ Map View fidelity)
    mm_earth1: Sprite,
    mm_earth2: Sprite,
    mm_earth3: Sprite,
    mm_diamond: Sprite,
    mm_key: Sprite,
    mm_skull: Sprite,
    mm_transporter: Sprite,
    mm_cage: Sprite,
    mm_safe: Sprite,
    mm_rock: Sprite,
    mm_egg: Sprite,
    mm_wall: Sprite,
    mm_wall_solid: Sprite,
    mm_wall_yellow: Sprite,
    mm_crown: Sprite,
    mm_time_capsule: Sprite,
    mm_repton: Sprite,
    logo: Sprite,
    font: MacFontRenderer,
}

impl Default for R2HiResRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl R2HiResRenderer {
    pub fn new() -> Self {
        let load = |bytes: &[u8]| Sprite::from_png_scaled(bytes, OBJ_PX, OBJ_PX);
        let mm = |bytes: &[u8]| {
            Sprite::from_png_scaled(bytes, 24 * HIRES_SCALE, 24 * HIRES_SCALE)
        };
        let b_earth1 = include_bytes!("../../../assets/sprites/earth_1.png");
        let b_earth2 = include_bytes!("../../../assets/sprites/earth_2.png");
        let b_earth3 = include_bytes!("../../../assets/sprites/earth_mesh.png");
        let b_diamond = include_bytes!("../../../assets/sprites/diamond.png");
        let b_key = include_bytes!("../../../assets/sprites/key.png");
        let b_skull = include_bytes!("../../../assets/sprites/r3_skull.png");
        let b_transporter = include_bytes!("../../../assets/sprites/r3_transporter.png");
        let b_cage = include_bytes!("../../../assets/sprites/r3_cage.png");
        let b_safe = include_bytes!("../../../assets/sprites/safe.png");
        let b_rock = include_bytes!("../../../assets/sprites/rock.png");
        let b_egg = include_bytes!("../../../assets/sprites/egg.png");
        let b_wall = include_bytes!("../../../assets/sprites/wall_brick_center.png");
        let b_wall_solid = include_bytes!("../../../assets/sprites/wall_solid_center.png");
        let b_wall_yellow = include_bytes!("../../../assets/sprites/wall_yellow_bricks.png");
        let b_crown = include_bytes!("../../../assets/sprites/r3_crown.png");
        let b_time_capsule = include_bytes!("../../../assets/sprites/r3_time_capsule.png");
        let b_repton_stand = include_bytes!("../../../assets/sprites/repton_stand.png");

        Self {
            earth1: load(b_earth1),
            earth2: load(b_earth2),
            earth3: load(b_earth3),
            diamond: load(b_diamond),
            key: load(b_key),
            skull: load(b_skull),
            transporter: load(b_transporter),
            cage: load(b_cage),
            safe: load(b_safe),
            rock: load(b_rock),
            egg: load(b_egg),
            wall: load(b_wall),
            wall_solid: load(b_wall_solid),
            wall_yellow: load(b_wall_yellow),
            crown: load(b_crown),
            time_capsule: load(b_time_capsule),
            repton_stand: load(b_repton_stand),
            repton_left: load(include_bytes!("../../../assets/sprites/repton_walk_left_1.png")),
            repton_right: load(include_bytes!("../../../assets/sprites/repton_walk_right_1.png")),
            repton_climb: load(include_bytes!("../../../assets/sprites/repton_climb_left.png")),
            explosion: load(include_bytes!("../../../assets/sprites/explosion_big.png")),
            egg_cracked: load(include_bytes!("../../../assets/sprites/egg_cracked.png")),
            monster_l: load(include_bytes!("../../../assets/sprites/monster_left_hand.png")),
            monster_r: load(include_bytes!("../../../assets/sprites/monster_right_hand.png")),
            spirit1: load(include_bytes!("../../../assets/sprites/r3_spirit_1.png")),
            spirit2: load(include_bytes!("../../../assets/sprites/r3_spirit_2.png")),
            mm_earth1: mm(b_earth1),
            mm_earth2: mm(b_earth2),
            mm_earth3: mm(b_earth3),
            mm_diamond: mm(b_diamond),
            mm_key: mm(b_key),
            mm_skull: mm(b_skull),
            mm_transporter: mm(b_transporter),
            mm_cage: mm(b_cage),
            mm_safe: mm(b_safe),
            mm_rock: mm(b_rock),
            mm_egg: mm(b_egg),
            mm_wall: mm(b_wall),
            mm_wall_solid: mm(b_wall_solid),
            mm_wall_yellow: mm(b_wall_yellow),
            mm_crown: mm(b_crown),
            mm_time_capsule: mm(b_time_capsule),
            mm_repton: mm(b_repton_stand),
            logo: Sprite::from_png_scaled(
                include_bytes!("../../../assets/screens/repton2_logo.png"),
                768 * HIRES_SCALE,
                192 * HIRES_SCALE,
            ),
            font: MacFontRenderer::new(),
        }
    }

    pub fn render(&mut self, game: &Repton2Game, fb: &mut [u32]) {
        match game.mode {
            R2Mode::Status => self.render_status(game, fb),
            R2Mode::Playing | R2Mode::Dying { .. } => self.render_playfield(game, fb),
            R2Mode::MiniMap { peek_screen } => self.render_minimap(game, peek_screen, fb),
            R2Mode::Completed => self.render_completed(game, fb),
        }
    }

    fn draw_text_2x(&mut self, fb: &mut [u32], x: isize, y: isize, text: &str, mut style: TextStyle) {
        style.size *= HIRES_SCALE as f32;
        self.font.draw_text(
            fb,
            (HIRES_W, HIRES_GAME_H),
            (x * HIRES_SCALE as isize, y * HIRES_SCALE as isize),
            text,
            style,
        );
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

    fn fill_backdrop(&self, fb: &mut [u32]) {
        for y in 0..HIRES_GAME_H {
            let t = y as f32 / (HIRES_GAME_H - 1) as f32;
            let r = (16.0 * (1.0 - t) + 10.0 * t) as u32;
            let g = (24.0 * (1.0 - t) + 14.0 * t) as u32;
            let b = (48.0 * (1.0 - t) + 28.0 * t) as u32;
            fb[y * HIRES_W..(y + 1) * HIRES_W].fill((r << 16) | (g << 8) | b);
        }
    }

    /// Render an authentic Repton 2 jigsaw puzzle piece (`obj >= 32`) directly from `repton2.bin`
    /// onto a framed golden tile so the assembled "REPTON 2 IS ENDED" picture is crisp & readable.
    fn draw_puzzle_piece(&self, fb: &mut [u32], obj: u8, sx: isize, sy: isize, clip: ClipRect) {
        let pal = [0x0018_2238u32, 0x00FF_D848, 0x0058_E8FF, 0x0078_F098];
        let cell_w = OBJ_PX as isize / 4; // 48px
        let cell_h = OBJ_PX as isize / 4; // 48px
        for py in 0..4usize {
            for px in 0..4usize {
                let bytes = lookup_subtile_bytes(obj, px, py);
                let cx0 = sx + (px as isize) * cell_w;
                let cy0 = sy + (py as isize) * cell_h;
                for (scan, &b) in bytes.iter().enumerate() {
                    let y0 = cy0 + (scan as isize) * 6;
                    let cols = [
                        pal[(((b >> 6) & 2) | ((b >> 3) & 1)) as usize],
                        pal[(((b >> 5) & 2) | ((b >> 2) & 1)) as usize],
                        pal[(((b >> 4) & 2) | ((b >> 1) & 1)) as usize],
                        pal[(((b >> 3) & 2) | (b & 1)) as usize],
                    ];
                    for dy in 0..6isize {
                        let y = y0 + dy;
                        if y < clip.y0 || y >= clip.y1 {
                            continue;
                        }
                        let row = (y as usize) * HIRES_W;
                        for (k, &c) in cols.iter().enumerate() {
                            let x0 = (cx0 + (k as isize) * 12).max(clip.x0);
                            let x1 = (cx0 + ((k as isize) + 1) * 12).min(clip.x1);
                            if x0 < x1 {
                                fb[row + x0 as usize..row + x1 as usize].fill(c);
                            }
                        }
                    }
                }
            }
        }
    }

    fn render_playfield(&mut self, game: &Repton2Game, fb: &mut [u32]) {
        let margin = VIEW_X0 as usize;
        for y in 0..HIRES_GAME_H {
            let row = &mut fb[y * HIRES_W..(y + 1) * HIRES_W];
            row[..margin].fill(0x000E_111A);
            row[margin + PLAYFIELD_PX..HIRES_W].fill(0x000E_111A);
        }
        Self::fill_rect(fb, 96, 0, 768, GAME_H, 0x0014_1B2D);

        let vx = (game.view_x as i8) as isize;
        let vy = (game.view_y as i8) as isize;
        let clip = ClipRect {
            x0: VIEW_X0,
            y0: 0,
            x1: VIEW_X0 + PLAYFIELD_PX as isize,
            y1: HIRES_GAME_H as isize,
        };

        let tiles = game.current_tiles();
        let ox_min = vx.div_euclid(4) - 1;
        let ox_max = (vx + 31).div_euclid(4) + 1;
        let oy_min = vy.div_euclid(4) - 1;
        let oy_max = (vy + 31).div_euclid(4) + 1;

        for oy in oy_min..=oy_max {
            for ox in ox_min..=ox_max {
                let obj = if (0..32).contains(&ox) && (0..32).contains(&oy) {
                    tiles[(oy as usize) * 32 + (ox as usize)]
                } else {
                    r2_obj::WALL_FIRST
                };
                if r2_obj::is_empty(obj) {
                    continue;
                }
                let sx = VIEW_X0 + (ox * 4 - vx) * TILE_PX;
                let sy = (oy * 4 - vy) * TILE_PX;
                if r2_obj::is_puzzle(obj) {
                    self.draw_puzzle_piece(fb, obj, sx, sy, clip);
                    continue;
                }
                let sp = match obj {
                    r2_obj::EARTH_1 => &self.earth1,
                    r2_obj::EARTH_2 => &self.earth2,
                    r2_obj::EARTH_3 => &self.earth3,
                    r2_obj::DIAMOND => &self.diamond,
                    r2_obj::KEY => &self.key,
                    r2_obj::SKULL => &self.skull,
                    r2_obj::SPIRIT_OR_FINISH => &self.crown, // Starport Finish beacon on Screen A
                    r2_obj::STATUS_TRIGGER => &self.time_capsule,
                    r2_obj::TRANSPORTER => &self.transporter,
                    r2_obj::CAGE => &self.cage,
                    r2_obj::SAFE => &self.safe,
                    r2_obj::ROCK => &self.rock,
                    r2_obj::EGG => &self.egg,
                    16..=21 => &self.wall,
                    22..=25 => &self.wall_solid,
                    _ => &self.wall_yellow,
                };
                sp.blit_clipped(fb, sx, sy, clip);
            }
        }

        // Draw Monsters
        let hand_r = (game.main_loop_counter & 0x08) != 0;
        for (mx, my, wait) in game.active_monsters() {
            let sx = VIEW_X0 + ((mx.wrapping_sub(game.view_x) as i8) as isize) * TILE_PX;
            let sy = ((my.wrapping_sub(game.view_y) as i8) as isize) * TILE_PX;
            let sp = if wait < 64 {
                &self.egg_cracked
            } else if hand_r {
                &self.monster_r
            } else {
                &self.monster_l
            };
            sp.blit_clipped(fb, sx, sy, clip);
        }

        // Draw Spirits
        for (spx, spy, frame) in game.active_spirits() {
            let sx = VIEW_X0 + ((spx.wrapping_sub(game.view_x) as i8) as isize) * TILE_PX;
            let sy = ((spy.wrapping_sub(game.view_y) as i8) as isize) * TILE_PX;
            let sp = if (frame & 1) == 0 {
                &self.spirit1
            } else {
                &self.spirit2
            };
            sp.blit_clipped(fb, sx, sy, clip);
        }

        // Draw Screen A Meteors
        for (mx, my) in game.active_meteors() {
            let sx = VIEW_X0 + ((mx.wrapping_sub(game.view_x) as i8) as isize) * TILE_PX + 24;
            let sy = ((my.wrapping_sub(game.view_y) as i8) as isize) * TILE_PX + 24;
            let lx = (sx / HIRES_SCALE as isize).clamp(0, WIN_W as isize - 32) as usize;
            let ly = (sy / HIRES_SCALE as isize).clamp(0, GAME_H as isize - 32) as usize;
            if sx >= clip.x0 && sx < clip.x1 - 48 && sy >= clip.y0 && sy < clip.y1 - 48 {
                Self::fill_rect(fb, lx, ly, 24, 24, 0x00FF_6820);
                Self::fill_rect(fb, lx + 4, ly + 4, 16, 16, 0x00FF_E858);
            }
        }

        // Draw Repton
        let rx = VIEW_X0 + 14 * TILE_PX;
        let ry = 14 * TILE_PX;
        let r_sp = if matches!(game.mode, R2Mode::Dying { .. }) {
            &self.explosion
        } else if game.vert_dir != 0 {
            &self.repton_climb
        } else if game.horiz_dir < 0 {
            &self.repton_left
        } else if game.horiz_dir > 0 {
            &self.repton_right
        } else {
            &self.repton_stand
        };
        r_sp.blit_clipped(fb, rx, ry, clip);

        // Side HUD showing current Screen Letter
        let scr_lbl = format!("SCR {}", game.current_screen_letter());
        self.draw_text_2x(
            fb,
            48,
            40,
            &scr_lbl,
            TextStyle {
                size: 18.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );
    }

    fn render_status(&mut self, game: &Repton2Game, fb: &mut [u32]) {
        let s = HIRES_SCALE as isize;
        let hw = HIRES_W as isize;
        let hh = HIRES_GAME_H as isize;
        self.fill_backdrop(fb);

        // Matching red brick side borders (identical to Repton+ Status Screen)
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
            self.wall.blit_clipped(fb, -44 * s, y, left_clip);
            self.wall.blit_clipped(fb, hw - 52 * s, y, right_clip);
        }

        self.logo.blit_clipped(fb, 96 * s, 14 * s, FULL_CLIP);

        // Matching 4 flanking character sprites
        self.repton_stand.blit_clipped(fb, 108 * s, 280 * s, FULL_CLIP);
        self.diamond.blit_clipped(fb, 108 * s, 410 * s, FULL_CLIP);
        self.spirit1.blit_clipped(fb, 756 * s, 280 * s, FULL_CLIP);
        self.monster_l.blit_clipped(fb, 756 * s, 410 * s, FULL_CLIP);

        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            216,
            "Repton 2  •  16-Screen World Quest",
            TextStyle {
                size: 23.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );

        // Centered stats panel matching Repton+ dimensions (232, 254, 496, 338)
        Self::fill_rect(fb, 232, 254, 496, 338, 0x0016_2036);
        Self::stroke_rect(fb, 232, 254, 496, 338, 0x0046_5A82);

        let visited = game.screens.iter().filter(|sc| sc.visited).count();
        let rows: [(&str, String, &str, bool); 9] = [
            ("Score", format!("{}", game.score), "", false),
            ("Lives", format!("{}", (game.lives + 1).max(0)), "", false),
            (
                "Screen",
                format!("{} ({}/16)", game.current_screen_letter(), visited),
                "(M - Map)",
                false,
            ),
            (
                "Diamonds",
                format!("{}", game.counters.diamonds),
                if game.counters.diamonds == 0 { "OPEN" } else { "" },
                game.counters.diamonds == 0,
            ),
            (
                "Earth",
                format!("{}", game.counters.earth),
                if game.counters.earth == 0 { "OPEN" } else { "" },
                game.counters.earth == 0,
            ),
            (
                "Monsters",
                format!("{}", game.counters.monsters),
                if game.counters.monsters == 0 { "OPEN" } else { "" },
                game.counters.monsters == 0,
            ),
            (
                "Puzzles",
                format!("{} / 42", game.counters.puzzle_pieces),
                if game.counters.puzzle_pieces <= 1 { "OPEN" } else { "" },
                game.counters.puzzle_pieces <= 1,
            ),
            (
                "Transporters",
                format!("{} / 64", game.counters.transporters),
                if game.counters.transporters == 0 { "OPEN" } else { "" },
                game.counters.transporters == 0,
            ),
            (
                "Sound / Music",
                format!(
                    "{} / {}",
                    if game.sound_on { "On" } else { "Off" },
                    if game.music_on { "On" } else { "Off" }
                ),
                "(F5 / F6)",
                false,
            ),
        ];

        let label_st = TextStyle {
            size: 20.0,
            bold: false,
            rgb: 0x008A_E898,
            align: TextAlign::Right,
            shadow: true,
        };
        let hint_st = TextStyle {
            size: 16.0,
            bold: false,
            rgb: 0x0094_A6C8,
            align: TextAlign::Right,
            shadow: false,
        };

        for (i, (label, val, hint, done)) in rows.iter().enumerate() {
            let y = 266 + (i as isize) * 35;
            self.draw_text_2x(fb, 424, y, &format!("{} :", label), label_st);
            self.draw_text_2x(
                fb,
                444,
                y,
                val,
                TextStyle {
                    size: 20.0,
                    bold: true,
                    rgb: if *done { 0x0078_F098 } else { 0x00FF_F4D0 },
                    align: TextAlign::Left,
                    shadow: true,
                },
            );
            if !hint.is_empty() {
                let mut hst = hint_st;
                if *done {
                    hst.rgb = 0x0078_F098;
                    hst.bold = true;
                }
                self.draw_text_2x(fb, 708, y + 2, hint, hst);
            }
        }

        // Matching 4-line coloured key prompts at the bottom (identical to Repton+)
        let prompt4 = if game.save_flash > 0 {
            "World progress saved to disk!"
        } else {
            "Press F4 to save world  (R to restart)"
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

    fn render_minimap(&mut self, game: &Repton2Game, peek_screen: usize, fb: &mut [u32]) {
        let mm_tile = 24 * HIRES_SCALE;
        let clip = ClipRect {
            x0: VIEW_X0,
            y0: 0,
            x1: VIEW_X0 + PLAYFIELD_PX as isize,
            y1: HIRES_GAME_H as isize,
        };
        Self::fill_rect(fb, 0, 0, WIN_W, GAME_H, 0x000E_111A);
        Self::fill_rect(fb, 96, 0, 768, GAME_H, 0x0010_1828);

        let tiles = &game.screens[peek_screen].tiles;
        // On Screen A, highlight the 12×7 jigsaw puzzle assembly zone (x=12..23, y=24..30)
        // so the open bottom area is clearly identified as the "REPTON 2 IS ENDED" puzzle board.
        if peek_screen == 0 {
            let px0 = 96 + 12 * 24;
            let py0 = 24 * 24;
            let pw = 12 * 24;
            let ph = 7 * 24;
            Self::fill_rect(fb, px0, py0, pw, ph, 0x0015_2036);
            Self::stroke_rect(fb, px0 - 2, py0 - 2, pw + 4, ph + 4, 0x0060_78A8);
            let collected = 42u32.saturating_sub(game.counters.puzzle_pieces);
            if collected == 0 {
                self.draw_text_2x(
                    fb,
                    (px0 + pw / 2) as isize,
                    (py0 + ph / 2 - 14) as isize,
                    "PUZZLE AREA (0 / 42)",
                    TextStyle {
                        size: 16.0,
                        bold: true,
                        rgb: 0x007A_94C4,
                        align: TextAlign::Center,
                        shadow: false,
                    },
                );
            }
        }
        for y in 0..32usize {
            for x in 0..32usize {
                let obj = tiles[y * 32 + x];
                if r2_obj::is_empty(obj) {
                    continue;
                }
                let dx = VIEW_X0 + (x * mm_tile) as isize;
                let dy = (y * mm_tile) as isize;
                if r2_obj::is_puzzle(obj) {
                    // Golden framed jigsaw piece thumbnail on the mini-map
                    let lx = 96 + x * 24;
                    let ly = y * 24;
                    Self::fill_rect(fb, lx + 1, ly + 1, 22, 22, 0x0026_3858);
                    Self::stroke_rect(fb, lx + 1, ly + 1, 22, 22, 0x00FF_D848);
                    Self::fill_rect(fb, lx + 6, ly + 6, 12, 12, 0x00FF_C030);
                    continue;
                }
                let sp = match obj {
                    r2_obj::EARTH_1 => &self.mm_earth1,
                    r2_obj::EARTH_2 => &self.mm_earth2,
                    r2_obj::EARTH_3 => &self.mm_earth3,
                    r2_obj::DIAMOND => &self.mm_diamond,
                    r2_obj::KEY => &self.mm_key,
                    r2_obj::SKULL => &self.mm_skull,
                    r2_obj::SPIRIT_OR_FINISH => &self.mm_crown,
                    r2_obj::STATUS_TRIGGER => &self.mm_time_capsule,
                    r2_obj::TRANSPORTER => &self.mm_transporter,
                    r2_obj::CAGE => &self.mm_cage,
                    r2_obj::SAFE => &self.mm_safe,
                    r2_obj::ROCK => &self.mm_rock,
                    r2_obj::EGG => &self.mm_egg,
                    16..=21 => &self.mm_wall,
                    22..=25 => &self.mm_wall_solid,
                    _ => &self.mm_wall_yellow,
                };
                sp.blit_clipped(fb, dx, dy, clip);
            }
        }

        // Pulsing Repton position marker + glowing reticle (matching Repton+)
        if peek_screen == game.current_screen {
            let (rx, ry) = game.repton_map_pos();
            let blink = (game.main_loop_counter & 0x10) == 0;
            let mx = VIEW_X0 + (rx * mm_tile) as isize;
            let my = (ry * mm_tile) as isize;
            let lx = 96 + rx * 24;
            let ly = ry * 24;
            let bg_col = if blink { 0x0024_3C5A } else { 0x0018_283E };
            Self::fill_rect(fb, lx, ly, 24, 24, bg_col);
            self.mm_repton.blit_clipped(fb, mx, my, clip);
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
        }

        let title = format!("MAP {}", (b'A' + peek_screen as u8) as char);
        self.draw_text_2x(
            fb,
            48,
            320,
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
            48,
            354,
            "32x32",
            TextStyle {
                size: 13.0,
                bold: false,
                rgb: 0x007E_94BC,
                align: TextAlign::Center,
                shadow: false,
            },
        );
        self.draw_text_2x(
            fb,
            WIN_W as isize - 48,
            320,
            "L / R",
            TextStyle {
                size: 16.0,
                bold: true,
                rgb: 0x00A8_C2E8,
                align: TextAlign::Center,
                shadow: true,
            },
        );
        self.draw_text_2x(
            fb,
            WIN_W as isize - 48,
            352,
            "SPACE",
            TextStyle {
                size: 13.0,
                bold: false,
                rgb: 0x007E_94BC,
                align: TextAlign::Center,
                shadow: false,
            },
        );
    }

    fn render_completed(&mut self, game: &Repton2Game, fb: &mut [u32]) {
        self.fill_backdrop(fb);
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            240,
            "REPTON 2 IS ENDED!",
            TextStyle {
                size: 42.0,
                bold: true,
                rgb: 0x00FF_E252,
                align: TextAlign::Center,
                shadow: true,
            },
        );
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            340,
            &format!("Final Score: {}", game.score),
            TextStyle {
                size: 28.0,
                bold: true,
                rgb: 0x0078_F098,
                align: TextAlign::Center,
                shadow: true,
            },
        );
        self.draw_text_2x(
            fb,
            WIN_W as isize / 2,
            460,
            "Press SPACE to start a new 16-screen quest",
            TextStyle {
                size: 20.0,
                bold: false,
                rgb: 0x00C8_D6F0,
                align: TextAlign::Center,
                shadow: true,
            },
        );
    }
}
