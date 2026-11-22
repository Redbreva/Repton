#!/usr/bin/env python3
"""3D SDF Raymarched Blinn-Phong Sprite Renderer for BBC Micro Repton Hi-Res mode.

Renders realistic 3D-shaded sprites (Rock, Safe, Key, Diamond, Egg, Cracked Egg,
Monster poses, and all 13 Repton poses) at 256x256 supersampled resolution using
3D Signed Distance Fields (SDFs), smooth-min organic blending, procedural 3D bump
normals, Blinn-Phong specular + rim lighting, and 3D ambient occlusion, then
downsamples cleanly with LANCZOS to 128x128 RGBA PNGs in `assets/sprites/`.
"""

import math
import os
import numpy as np
from PIL import Image

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SPRITES_DIR = os.path.join(ROOT, "assets", "sprites")

RES = 256
OUT = 128

# Normalized light directions (X right, Y up, Z toward camera)
def norm3(v):
    v = np.asarray(v, dtype=np.float32)
    return v / np.linalg.norm(v)

KEY_LIGHT = norm3([-0.52, 0.62, 0.58])
FILL_LIGHT = norm3([0.65, -0.25, 0.71])
RIM_LIGHT = norm3([0.55, 0.55, -0.62])
VIEW_DIR = np.array([0.0, 0.0, 1.0], dtype=np.float32)


# ---------------------------------------------------------------------------
# Vectorized 3D SDF Primitives & Operators
# ---------------------------------------------------------------------------

def sd_sphere(x, y, z, cx, cy, cz, r):
    return np.sqrt((x - cx) ** 2 + (y - cy) ** 2 + (z - cz) ** 2) - r


def sd_ellipsoid(x, y, z, cx, cy, cz, rx, ry, rz):
    px, py, pz = (x - cx) / rx, (y - cy) / ry, (z - cz) / rz
    k0 = np.sqrt(px * px + py * py + pz * pz + 1e-12)
    qx, qy, qz = (x - cx) / (rx * rx), (y - cy) / (ry * ry), (z - cz) / (rz * rz)
    k1 = np.sqrt(qx * qx + qy * qy + qz * qz + 1e-12)
    return k0 * (k0 - 1.0) / k1


def sd_capsule(x, y, z, ax, ay, az, bx, by, bz, r):
    pax, pay, paz = x - ax, y - ay, z - az
    bax, bay, baz = bx - ax, by - ay, bz - az
    denom = bax * bax + bay * bay + baz * baz + 1e-12
    h = np.clip((pax * bax + pay * bay + paz * baz) / denom, 0.0, 1.0)
    dx, dy, dz = pax - bax * h, pay - bay * h, paz - baz * h
    return np.sqrt(dx * dx + dy * dy + dz * dz) - r


def sd_round_box(x, y, z, cx, cy, cz, bx, by, bz, r):
    qx = np.abs(x - cx) - bx
    qy = np.abs(y - cy) - by
    qz = np.abs(z - cz) - bz
    ox = np.maximum(qx, 0.0)
    oy = np.maximum(qy, 0.0)
    oz = np.maximum(qz, 0.0)
    outside = np.sqrt(ox * ox + oy * oy + oz * oz)
    inside = np.minimum(np.maximum(qx, np.maximum(qy, qz)), 0.0)
    return outside + inside - r


def sd_cylinder_z(x, y, z, cx, cy, cz, r, hz):
    dxy = np.sqrt((x - cx) ** 2 + (y - cy) ** 2) - r
    dz = np.abs(z - cz) - hz
    return np.minimum(np.maximum(dxy, dz), 0.0) + np.sqrt(
        np.maximum(dxy, 0.0) ** 2 + np.maximum(dz, 0.0) ** 2
    )


def sd_torus_z(x, y, z, cx, cy, cz, R, r):
    q = np.sqrt((x - cx) ** 2 + (y - cy) ** 2) - R
    return np.sqrt(q * q + (z - cz) ** 2) - r


def sd_cone_y(x, y, z, cx, cy, cz, r_base, height, invert=False):
    """Simple capped cone along Y."""
    dy = (cy - y) if invert else (y - cy)
    t = np.clip(dy / height, 0.0, 1.0)
    r = r_base * (1.0 - t)
    d_rad = np.sqrt((x - cx) ** 2 + (z - cz) ** 2) - r
    d_y = np.maximum(-dy, dy - height)
    return np.maximum(d_rad, d_y)


def smin(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0.0, 1.0)
    return b * (1.0 - h) + a * h - k * h * (1.0 - h)


def fbm_3d(x, y, z):
    """Irregular rotated 3D trigonometric fBm for organic rock/scale bumpiness (no grid stripes)."""
    # Irrational rotation offsets avoid axis-aligned striping
    u = x * 1.0 + y * 0.618 + z * 0.382
    v = -x * 0.517 + y * 0.856 + z * 0.414
    w = x * 0.371 - y * 0.492 + z * 0.788
    n = np.sin(u * 2.7 + np.cos(v * 2.3)) * np.cos(w * 2.5 + np.sin(u * 1.9))
    n += 0.52 * np.sin(u * 5.9 - v * 4.7 + w * 5.3)
    n += 0.26 * np.cos(u * 11.7 + v * 10.3 - w * 12.1)
    n += 0.13 * np.sin(u * 22.3 - v * 24.1 + w * 19.7)
    return n * 0.65


# ---------------------------------------------------------------------------
# Core 3D Raymarcher + Blinn-Phong + AO Renderer
# ---------------------------------------------------------------------------

def render_sdf_scene(scene_fn, steps=52, max_z=2.4, min_z=-2.2, eps=0.004):
    """Raymarch an orthographic 3D SDF scene on [-1, 1]^2 and shade with Blinn-Phong + AO.

    `scene_fn(x, y, z)` returns `(dist, r, g, b, shininess, spec_strength, metallic)`.
    """
    lin = np.linspace(-1.0, 1.0, RES, dtype=np.float32)
    xx, yy = np.meshgrid(lin, -lin)  # Y up

    # Ray starts at z = max_z marching in -Z direction
    zz = np.full_like(xx, max_z)
    hit = np.zeros_like(xx, dtype=bool)

    for _ in range(steps):
        d = scene_fn(xx, yy, zz)[0]
        newly_hit = (~hit) & (d < 0.0025)
        hit |= newly_hit
        active = (~hit) & (zz > min_z)
        if not np.any(active):
            break
        zz = np.where(active, zz - np.maximum(d * 0.82, 0.002), zz)

    rgba = np.zeros((RES, RES, 4), dtype=np.uint8)
    if not np.any(hit):
        return Image.fromarray(rgba, "RGBA")

    hx = xx[hit]
    hy = yy[hit]
    hz = zz[hit]

    # Material properties at hit points
    _, cr, cg, cb, shininess, spec_str, metallic = scene_fn(hx, hy, hz)

    # Central-difference 3D surface normals
    nx = scene_fn(hx + eps, hy, hz)[0] - scene_fn(hx - eps, hy, hz)[0]
    ny = scene_fn(hx, hy + eps, hz)[0] - scene_fn(hx, hy - eps, hz)[0]
    nz = scene_fn(hx, hy, hz + eps)[0] - scene_fn(hx, hy, hz - eps)[0]
    nlen = np.sqrt(nx * nx + ny * ny + nz * nz + 1e-12)
    nx, ny, nz = nx / nlen, ny / nlen, nz / nlen

    # 3D Ambient Occlusion (4 steps along normal)
    ao = np.ones_like(hx)
    for k, step_d in enumerate((0.035, 0.085, 0.16, 0.28)):
        d_ao = scene_fn(hx + nx * step_d, hy + ny * step_d, hz + nz * step_d)[0]
        ao -= (0.48 / (1.0 + k * 0.45)) * np.clip((step_d - d_ao) / step_d, 0.0, 1.0)
    ao = np.clip(ao, 0.10, 1.0)

    # Key light diffuse + Blinn-Phong specular
    ndotl_key = np.maximum(nx * KEY_LIGHT[0] + ny * KEY_LIGHT[1] + nz * KEY_LIGHT[2], 0.0)
    h_key = norm3(KEY_LIGHT + VIEW_DIR)
    ndoth_key = np.maximum(nx * h_key[0] + ny * h_key[1] + nz * h_key[2], 0.0)
    spec_key = (ndoth_key ** shininess) * spec_str

    # Fill light (subtle cool bounce)
    ndotl_fill = np.maximum(nx * FILL_LIGHT[0] + ny * FILL_LIGHT[1] + nz * FILL_LIGHT[2], 0.0)

    # Rim / Fresnel highlight for crisp 3D depth separation
    ndotv = np.maximum(nx * VIEW_DIR[0] + ny * VIEW_DIR[1] + nz * VIEW_DIR[2], 0.0)
    fresnel = (1.0 - ndotv) ** 3.2
    ndotl_rim = np.maximum(nx * RIM_LIGHT[0] + ny * RIM_LIGHT[1] + nz * RIM_LIGHT[2], 0.0)
    rim = fresnel * (0.20 + 0.65 * ndotl_rim)

    # Specular colour: white for dielectrics, tinted with albedo for metals
    sr = (1.0 - metallic) * 1.0 + metallic * np.clip(cr * 1.25 + 0.15, 0.0, 1.0)
    sg = (1.0 - metallic) * 1.0 + metallic * np.clip(cg * 1.25 + 0.15, 0.0, 1.0)
    sb = (1.0 - metallic) * 1.0 + metallic * np.clip(cb * 1.25 + 0.15, 0.0, 1.0)

    # Low dramatic ambient so 3D form & shadows pop
    hemi = 0.5 + 0.5 * ny
    amb_r = (0.07 + 0.09 * hemi) * ao
    amb_g = (0.08 + 0.09 * hemi) * ao
    amb_b = (0.12 + 0.10 * hemi) * ao

    # Combine lighting (dramatic key, deep shadow side, crisp specular)
    diff_r = cr * (amb_r + 1.05 * ndotl_key * (0.35 + 0.65 * ao) + 0.16 * ndotl_fill * ao)
    diff_g = cg * (amb_g + 1.02 * ndotl_key * (0.35 + 0.65 * ao) + 0.18 * ndotl_fill * ao)
    diff_b = cb * (amb_b + 0.96 * ndotl_key * (0.35 + 0.65 * ao) + 0.24 * ndotl_fill * ao)

    out_r = diff_r + sr * spec_key * (0.4 + 0.6 * ao) + (0.40 * sr + 0.60 * 0.68) * rim * 0.45
    out_g = diff_g + sg * spec_key * (0.4 + 0.6 * ao) + (0.40 * sg + 0.60 * 0.80) * rim * 0.45
    out_b = diff_b + sb * spec_key * (0.4 + 0.6 * ao) + (0.40 * sb + 0.60 * 1.00) * rim * 0.45

    # Rich contrast-preserving tone curve (no washed-out midtone lift)
    out_r = np.clip(out_r, 0.0, 1.0) ** 0.92
    out_g = np.clip(out_g, 0.0, 1.0) ** 0.92
    out_b = np.clip(out_b, 0.0, 1.0) ** 0.92

    rgba[hit, 0] = (out_r * 255.0).astype(np.uint8)
    rgba[hit, 1] = (out_g * 255.0).astype(np.uint8)
    rgba[hit, 2] = (out_b * 255.0).astype(np.uint8)
    rgba[hit, 3] = 255

    return Image.fromarray(rgba, "RGBA")


def save_3d(img, name):
    os.makedirs(SPRITES_DIR, exist_ok=True)
    out = img.resize((OUT, OUT), Image.Resampling.LANCZOS)
    out.save(os.path.join(SPRITES_DIR, name))


# Helper to blend materials by minimum distance
def pick_mat(d_cur, mats_cur, d_new, r, g, b, shin, spec, metal):
    sel = d_new < d_cur
    d_out = np.where(sel, d_new, d_cur)
    cr = np.where(sel, r, mats_cur[0])
    cg = np.where(sel, g, mats_cur[1])
    cb = np.where(sel, b, mats_cur[2])
    sh = np.where(sel, shin, mats_cur[3])
    sp = np.where(sel, spec, mats_cur[4])
    mt = np.where(sel, metal, mats_cur[5])
    return d_out, (cr, cg, cb, sh, sp, mt)


# ---------------------------------------------------------------------------
# 1. Realistic 3D Rock / Boulder
# ---------------------------------------------------------------------------

def smax(a, b, k):
    return -smin(-a, -b, k)


def render_rock():
    # Full-tile faceted granite boulder (touches edges cleanly, warmer/brighter stone so it pops!)
    rng = np.random.default_rng(1985)
    planes = []
    for _ in range(22):
        n = rng.normal(size=3).astype(np.float32)
        n /= np.linalg.norm(n)
        dist = float(rng.uniform(0.88, 0.99))
        planes.append((float(n[0]), float(n[1]), float(n[2]), dist))

    def scene(x, y, z):
        d = sd_sphere(x, y, z, 0.0, 0.0, 0.0, 1.02)
        for px, py, pz, pd in planes:
            plane_d = x * px + y * py + z * pz - pd
            d = smax(d, plane_d, 0.075)
        grain_n = fbm_3d(x * 2.2, y * 2.2, z * 2.2)
        d = d + grain_n * 0.014
        # Brighter warm sandy-granite stone with subtle mineral variation
        mineral = np.clip(0.5 + 0.5 * fbm_3d(x * 3.8 + 1.2, y * 3.8 - 0.7, z * 3.8 + 2.1), 0.0, 1.0)
        warm = np.clip(0.5 + 0.5 * (y * 0.4 - x * 0.3), 0.0, 1.0)
        r = 0.48 + 0.24 * mineral + 0.12 * warm
        g = 0.42 + 0.20 * mineral + 0.08 * warm
        b = 0.34 + 0.14 * mineral
        return d, np.clip(r, 0.12, 0.92), np.clip(g, 0.10, 0.86), np.clip(b, 0.08, 0.78), np.full_like(x, 28.0), np.full_like(x, 0.34), np.full_like(x, 0.06)

    return render_sdf_scene(scene, steps=56)


# ---------------------------------------------------------------------------
# 2. Realistic 3D Brushed-Steel Safe
# ---------------------------------------------------------------------------

def render_safe():
    def scene(x, y, z):
        # Full-tile beveled steel vault body (fills -0.96..+0.96 cleanly)
        d_body = sd_round_box(x, y, z, 0.0, 0.0, -0.15, 0.87, 0.87, 0.35, 0.09)
        # Recessed front door panel
        d_recess = sd_round_box(x, y, z, 0.0, 0.0, 0.24, 0.70, 0.70, 0.06, 0.04)
        d_door = np.maximum(d_body, -d_recess)
        # Inner steel door plate
        d_plate = sd_round_box(x, y, z, 0.0, 0.0, 0.15, 0.68, 0.68, 0.05, 0.03)
        d = np.minimum(d_door, d_plate)

        brush = 0.025 * np.sin(y * 95.0) + 0.015 * fbm_3d(x * 3.0, y * 3.0, z * 3.0)
        mats = (
            np.full_like(x, 0.34) + brush,
            np.full_like(x, 0.38) + brush,
            np.full_like(x, 0.44) + brush,
            np.full_like(x, 56.0),
            np.full_like(x, 0.80),
            np.full_like(x, 0.86),
        )

        # Heavy left hinges
        d_hinge = np.minimum(
            sd_cylinder_z(x, y, z, -0.74, 0.42, 0.20, 0.08, 0.12),
            sd_cylinder_z(x, y, z, -0.74, -0.42, 0.20, 0.08, 0.12),
        )
        d, mats = pick_mat(d, mats, d_hinge, 0.20, 0.23, 0.28, 48.0, 0.70, 0.88)

        # Corner steel rivets
        d_rivets = np.full_like(x, 9.0)
        for rx in (-0.66, 0.66):
            for ry in (-0.66, 0.66):
                d_rivets = np.minimum(d_rivets, sd_sphere(x, y, z, rx, ry, 0.24, 0.055))
        d, mats = pick_mat(d, mats, d_rivets, 0.58, 0.62, 0.68, 76.0, 0.95, 0.92)

        # Combination dial housing (dark gunmetal + chrome ring)
        d_dial_ring = sd_torus_z(x, y, z, 0.18, 0.0, 0.24, 0.26, 0.055)
        d, mats = pick_mat(d, mats, d_dial_ring, 0.68, 0.72, 0.78, 96.0, 1.05, 0.94)

        d_dial_face = sd_cylinder_z(x, y, z, 0.18, 0.0, 0.23, 0.22, 0.04)
        ang = np.arctan2(y, x - 0.18)
        ticks = (np.sin(ang * 12.0) > 0.72).astype(np.float32)
        d, mats = pick_mat(d, mats, d_dial_face, 0.08 + 0.55 * ticks, 0.10 + 0.55 * ticks, 0.13 + 0.55 * ticks, 64.0, 0.7, 0.6)

        d_dial_knob = sd_cylinder_z(x, y, z, 0.18, 0.0, 0.29, 0.10, 0.06)
        d, mats = pick_mat(d, mats, d_dial_knob, 0.76, 0.80, 0.86, 110.0, 1.10, 0.95)

        # Rich burnished brass vertical vault handle on left
        d_handle = sd_capsule(x, y, z, -0.34, -0.22, 0.30, -0.34, 0.22, 0.30, 0.065)
        d_handle = np.minimum(d_handle, sd_capsule(x, y, z, -0.34, 0.18, 0.20, -0.34, 0.18, 0.30, 0.045))
        d_handle = np.minimum(d_handle, sd_capsule(x, y, z, -0.34, -0.18, 0.20, -0.34, -0.18, 0.30, 0.045))
        d, mats = pick_mat(d, mats, d_handle, 0.88, 0.60, 0.12, 96.0, 1.10, 0.94)

        return (d,) + mats

    return render_sdf_scene(scene, steps=54)


# ---------------------------------------------------------------------------
# 3. Realistic 3D Ornate Gold/Brass Key
# ---------------------------------------------------------------------------

def render_key():
    def scene(x, y, z):
        # Slight diagonal heroic angle (rotated -20 deg around Z)
        c, s = math.cos(0.32), math.sin(0.32)
        rx = x * c - y * s
        ry = x * s + y * c

        # Ornate bow (torus + inner decorative trefoil rings)
        d_bow = sd_torus_z(rx, ry, z, 0.0, 0.46, 0.0, 0.30, 0.085)
        d_bow = smin(d_bow, sd_torus_z(rx, ry, z, 0.0, 0.46, 0.0, 0.17, 0.045), 0.04)
        # Decorative collar below bow
        d_collar = sd_ellipsoid(rx, ry, z, 0.0, 0.12, 0.0, 0.14, 0.07, 0.12)
        d_collar2 = sd_ellipsoid(rx, ry, z, 0.0, -0.02, 0.0, 0.11, 0.05, 0.10)
        # Cylindrical shaft
        d_shaft = sd_capsule(rx, ry, z, 0.0, 0.12, 0.0, 0.0, -0.78, 0.0, 0.072)
        # Key tip finial
        d_tip = sd_sphere(rx, ry, z, 0.0, -0.80, 0.0, 0.095)
        # Key bit / teeth
        d_t1 = sd_round_box(rx, ry, z, 0.20, -0.52, 0.0, 0.17, 0.055, 0.045, 0.02)
        d_t2 = sd_round_box(rx, ry, z, 0.16, -0.68, 0.0, 0.13, 0.055, 0.045, 0.02)
        d_t3 = sd_round_box(rx, ry, z, 0.25, -0.60, 0.0, 0.05, 0.11, 0.045, 0.02)

        d = smin(d_bow, d_collar, 0.04)
        d = smin(d, d_collar2, 0.03)
        d = smin(d, d_shaft, 0.03)
        d = smin(d, d_tip, 0.03)
        d = smin(d, d_t1, 0.02)
        d = smin(d, d_t2, 0.02)
        d = smin(d, d_t3, 0.02)

        # Deep lustrous 24k burnished gold metallic Blinn-Phong
        patina = 0.06 * fbm_3d(rx * 5.0, ry * 5.0, z * 5.0)
        r = np.clip(0.88 + patina, 0.55, 1.0)
        g = np.clip(0.58 + patina * 0.7, 0.34, 0.80)
        b = np.clip(0.10 + patina * 0.3, 0.04, 0.24)

        # Deep crimson ruby gemstone inlaid at top of bow
        d_gem = sd_sphere(rx, ry, z, 0.0, 0.76, 0.04, 0.075)
        mats = (r, g, b, np.full_like(x, 112.0), np.full_like(x, 1.25), np.full_like(x, 0.94))
        d, mats = pick_mat(d, mats, d_gem, 0.82, 0.06, 0.12, 150.0, 1.35, 0.12)
        return (d,) + mats

    return render_sdf_scene(scene, steps=54)


# ---------------------------------------------------------------------------
# 4. Realistic 3D Faceted Crystal Diamond
# ---------------------------------------------------------------------------

def render_diamond():
    def scene(x, y, z):
        # Full-tile 8-faceted octahedral crystal
        ax, ay, az = np.abs(x), np.abs(y), np.abs(z)
        d_oct = (ax + ay * 0.94 + az * 1.15 - 0.98) * 0.577
        d_bevel = np.maximum(
            (ax * 0.72 + ay * 0.72 + az * 1.1 - 0.88) * 0.65,
            (ax * 0.95 + ay * 0.45 + az * 1.0 - 0.90) * 0.65,
        )
        d = np.maximum(d_oct, d_bevel)
        # Rich icy sapphire-cyan crystal refraction
        ice = np.clip(0.45 + 0.45 * y - 0.30 * ax, 0.05, 1.0)
        r = 0.22 + 0.68 * ice
        g = 0.58 + 0.38 * ice
        b = 0.88 + 0.12 * ice
        return d, r, g, b, np.full_like(x, 160.0), np.full_like(x, 1.55), np.full_like(x, 0.28)

    return render_sdf_scene(scene, steps=52, eps=0.0025)


# ---------------------------------------------------------------------------
# 5. Realistic 3D Golden Giant Egg & Cracked Egg
# ---------------------------------------------------------------------------

def render_egg(cracked=False):
    def scene(x, y, z):
        taper = 1.0 - 0.22 * np.clip(y, -0.9, 0.95)
        rx = 0.78 * taper
        ry = 0.97
        rz = 0.78 * taper
        pores = 0.003 * fbm_3d(x * 7.0, y * 7.0, z * 7.0)
        d = sd_ellipsoid(x, y, z, 0.0, 0.0, 0.0, rx, ry, rz) + pores

        mottle = np.clip(0.5 + 0.5 * fbm_3d(x * 3.2, y * 3.2, z * 3.2), 0.0, 1.0)
        r = 0.88 - 0.14 * mottle
        g = 0.62 - 0.16 * mottle
        b = 0.12 - 0.06 * mottle
        mats = (r, g, b, np.full_like(x, 48.0), np.full_like(x, 0.58), np.full_like(x, 0.08))

        if cracked:
            # Deep jagged 3D crack carved across front of egg
            zig = 0.12 * np.sin(x * 16.0) + 0.06 * np.cos(x * 31.0)
            crack_band = np.abs(y - zig) - 0.042
            crack_z = z - 0.05
            crack_cut = np.maximum(-crack_band, crack_z)
            # Carve crevice
            d_carved = np.maximum(d, crack_cut)
            # Dark interior shell cavity visible inside crack
            in_crack = (crack_band < 0.025) & (z > 0.0)
            cr = np.where(in_crack, 0.10, mats[0])
            cg = np.where(in_crack, 0.07, mats[1])
            cb = np.where(in_crack, 0.05, mats[2])
            d = np.where(in_crack, d + 0.045, d_carved)
            mats = (cr, cg, cb, mats[3], np.where(in_crack, 0.05, mats[4]), mats[5])

        return (d,) + mats

    return render_sdf_scene(scene, steps=54)


# ---------------------------------------------------------------------------
# 6. Realistic 3D Sculpted Reptile Monster (3 poses)
# ---------------------------------------------------------------------------

def render_monster(pose="stand"):
    def scene(x, y, z):
        scales = 0.012 * np.sin(x * 26.0) * np.sin(y * 26.0)

        # Muscular scaly body & head (smooth-unioned 3D forms)
        d_torso = sd_ellipsoid(x, y, z, 0.0, -0.08, 0.0, 0.54, 0.56, 0.44) + scales
        d_head = sd_ellipsoid(x, y, z, 0.0, 0.42, 0.06, 0.44, 0.34, 0.40) + scales
        d_snout = sd_ellipsoid(x, y, z, 0.0, 0.30, 0.34, 0.32, 0.18, 0.24) + scales * 0.5
        d_body = smin(d_torso, d_head, 0.14)
        d_body = smin(d_body, d_snout, 0.08)

        # Heavy angry brow ridges
        d_brow_l = sd_capsule(x, y, z, -0.34, 0.58, 0.30, -0.08, 0.50, 0.36, 0.075)
        d_brow_r = sd_capsule(x, y, z, 0.34, 0.58, 0.30, 0.08, 0.50, 0.36, 0.075)
        d_body = smin(d_body, np.minimum(d_brow_l, d_brow_r), 0.05)

        # Muscular legs
        d_leg_l = sd_capsule(x, y, z, -0.28, -0.45, 0.0, -0.34, -0.82, 0.06, 0.15)
        d_leg_r = sd_capsule(x, y, z, 0.28, -0.45, 0.0, 0.34, -0.82, 0.06, 0.15)
        d_body = smin(d_body, np.minimum(d_leg_l, d_leg_r), 0.08)

        # Articulated arms based on pose
        l_up = pose == "left"
        r_up = pose == "right"
        if l_up:
            d_arm_l = sd_capsule(x, y, z, -0.44, 0.12, 0.0, -0.78, 0.58, 0.14, 0.12)
        else:
            d_arm_l = sd_capsule(x, y, z, -0.44, 0.08, 0.0, -0.78, -0.24, 0.12, 0.12)
        if r_up:
            d_arm_r = sd_capsule(x, y, z, 0.44, 0.12, 0.0, 0.78, 0.58, 0.14, 0.12)
        else:
            d_arm_r = sd_capsule(x, y, z, 0.44, 0.08, 0.0, 0.78, -0.24, 0.12, 0.12)
        d_body = smin(d_body, np.minimum(d_arm_l, d_arm_r), 0.07)

        # Carve open snarling mouth cavity
        d_mouth_cut = sd_ellipsoid(x, y, z, 0.0, 0.21, 0.46, 0.28, 0.11, 0.22)
        d_body = np.maximum(d_body, -d_mouth_cut)

        # Green wet reptile skin material
        tex = np.clip(0.5 + 0.5 * fbm_3d(x * 5.0, y * 5.0, z * 5.0), 0.0, 1.0)
        in_mouth = d_mouth_cut < 0.03
        cr = np.where(in_mouth, 0.45, 0.08 + 0.08 * tex)
        cg = np.where(in_mouth, 0.04, 0.42 + 0.18 * tex)
        cb = np.where(in_mouth, 0.07, 0.09 + 0.06 * tex)
        mats = (cr, cg, cb, np.full_like(x, 44.0), np.full_like(x, 0.56), np.full_like(x, 0.06))
        d = d_body

        # Ribbed golden-yellow belly armor plates
        rib = 0.015 * np.sin(y * 32.0)
        d_belly = sd_ellipsoid(x, y, z, 0.0, -0.16, 0.20, 0.34, 0.38, 0.28) + rib
        d, mats = pick_mat(d, mats, d_belly, 0.86, 0.68, 0.12, 34.0, 0.40, 0.05)

        # Glossy 3D eyeballs + red/black reptilian pupils
        d_eye_l = sd_sphere(x, y, z, -0.18, 0.44, 0.34, 0.125)
        d_eye_r = sd_sphere(x, y, z, 0.18, 0.44, 0.34, 0.125)
        d_eyes = np.minimum(d_eye_l, d_eye_r)
        pupil_l = (x + 0.16) ** 2 + (y - 0.43) ** 2 < 0.048 ** 2
        pupil_r = (x - 0.16) ** 2 + (y - 0.43) ** 2 < 0.048 ** 2
        iris_l = (x + 0.16) ** 2 + (y - 0.43) ** 2 < 0.075 ** 2
        iris_r = (x - 0.16) ** 2 + (y - 0.43) ** 2 < 0.075 ** 2
        is_pupil = pupil_l | pupil_r
        is_iris = (iris_l | iris_r) & (~is_pupil)
        er = np.where(is_pupil, 0.04, np.where(is_iris, 0.92, 0.96))
        eg = np.where(is_pupil, 0.04, np.where(is_iris, 0.24, 0.96))
        eb = np.where(is_pupil, 0.05, np.where(is_iris, 0.08, 0.92))
        d, mats = pick_mat(d, mats, d_eyes, er, eg, eb, 140.0, 1.25, 0.05)

        # 3D Conical white fangs inside mouth
        d_fangs = np.full_like(x, 9.0)
        for fx in (-0.16, -0.055, 0.055, 0.16):
            d_fangs = np.minimum(d_fangs, sd_cone_y(x, y, z, fx, 0.28, 0.44, 0.042, 0.11, invert=True))
        d, mats = pick_mat(d, mats, d_fangs, 0.96, 0.95, 0.88, 90.0, 0.85, 0.05)

        # Ivory claws on feet
        d_claws = np.full_like(x, 9.0)
        for fx in (-0.42, -0.28, 0.28, 0.42):
            d_claws = np.minimum(d_claws, sd_cone_y(x, y, z, fx, -0.80, 0.16, 0.045, 0.12, invert=True))
        d, mats = pick_mat(d, mats, d_claws, 0.92, 0.90, 0.80, 72.0, 0.70, 0.05)

        return (d,) + mats

    return render_sdf_scene(scene, steps=56)


# ---------------------------------------------------------------------------
# 7. Realistic 3D Sculpted Repton Hero (13 poses)
# ---------------------------------------------------------------------------

def render_repton(pose="stand"):
    facing = 0
    arm_l_up = False
    arm_r_up = False
    leg_l_y = 0.0
    leg_r_y = 0.0
    stride = 0.0
    head_yaw = 0.0
    torso_tilt = 0.0

    if pose == "stand":
        pass
    elif pose == "look_r":
        head_yaw = -1.15
        torso_tilt = -0.06
    elif pose == "look_l":
        head_yaw = 1.15
        torso_tilt = 0.06
    elif pose == "climb_l":
        arm_l_up = True
        leg_l_y = 0.18
        leg_r_y = -0.04
        torso_tilt = 0.09
    elif pose == "climb_r":
        arm_r_up = True
        leg_l_y = -0.04
        leg_r_y = 0.18
        torso_tilt = -0.09
    elif pose.startswith("walk_r_"):
        facing = 1
        frame = int(pose[-1])
        stride = [0.30, 0.11, -0.11, -0.30][frame - 1]
    elif pose.startswith("walk_l_"):
        facing = -1
        frame = int(pose[-1])
        stride = [0.30, 0.11, -0.11, -0.30][frame - 1]

    def scene(x, y, z):
        # Mirror X for left-facing walk so right & left are symmetrical
        px = -x if facing < 0 else x
        scales = 0.007 * np.sin(px * 28.0) * np.sin(y * 28.0)

        if facing == 0:
            # Full-height dynamic front/climbing 3D hero (head reaches +0.97, boots touch -0.97!)
            # Slight torso/shoulder tilt for natural body weight & shoulder motion
            ct, st = math.cos(torso_tilt), math.sin(torso_tilt)
            tx = px * ct - (y + 0.05) * st
            ty = px * st + (y + 0.05) * ct - 0.05

            # Head rotated around Y by head_yaw on top of the tilted neck
            cy, sy = math.cos(head_yaw), math.sin(head_yaw)
            hx = tx * cy + (z - 0.06) * sy
            hz = -tx * sy + (z - 0.06) * cy + 0.06

            d_head = sd_ellipsoid(hx, ty, hz, 0.0, 0.62, 0.06, 0.42, 0.34, 0.38) + scales
            d_snout = sd_ellipsoid(hx, ty, hz, 0.0, 0.50, 0.35, 0.28, 0.16, 0.24) + scales * 0.5
            d_neck = sd_capsule(tx, ty, z, 0.0, 0.26, 0.02, 0.0, 0.42, 0.04, 0.15)
            d_head = smin(smin(d_head, d_snout, 0.09), d_neck, 0.07)
            d_smile = sd_torus_z(hx, ty, hz, 0.0, 0.51, 0.52, 0.16, 0.025)
            d_head = np.maximum(d_head, -np.where(ty < 0.49, d_smile, 1.0))

            # Dynamic shoulder positions move WITH the arms!
            sh_l_y = 0.24 if arm_l_up else (0.14 if head_yaw < 0 else 0.10)
            sh_r_y = 0.24 if arm_r_up else (0.14 if head_yaw > 0 else 0.10)

            # Articulated upper arm + bent elbow + forearm + hand
            if arm_l_up:
                d_al1 = sd_capsule(tx, ty, z, -0.42, sh_l_y, 0.02, -0.72, 0.46, 0.14, 0.125)
                d_al2 = sd_capsule(tx, ty, z, -0.72, 0.46, 0.14, -0.84, 0.78, 0.22, 0.11)
                d_hl = sd_sphere(tx, ty, z, -0.85, 0.82, 0.24, 0.125)
            else:
                el_y = -0.06 + (0.06 if head_yaw < 0 else 0.0)
                d_al1 = sd_capsule(tx, ty, z, -0.42, sh_l_y, 0.02, -0.74, el_y, 0.10, 0.125)
                d_al2 = sd_capsule(tx, ty, z, -0.74, el_y, 0.10, -0.80, -0.34, 0.18, 0.11)
                d_hl = sd_sphere(tx, ty, z, -0.80, -0.37, 0.20, 0.12)
            d_al = smin(smin(d_al1, d_al2, 0.06), d_hl, 0.04)

            if arm_r_up:
                d_ar1 = sd_capsule(tx, ty, z, 0.42, sh_r_y, 0.02, 0.72, 0.46, 0.14, 0.125)
                d_ar2 = sd_capsule(tx, ty, z, 0.72, 0.46, 0.14, 0.84, 0.78, 0.22, 0.11)
                d_hr = sd_sphere(tx, ty, z, 0.85, 0.82, 0.24, 0.125)
            else:
                er_y = -0.06 + (0.06 if head_yaw > 0 else 0.0)
                d_ar1 = sd_capsule(tx, ty, z, 0.42, sh_r_y, 0.02, 0.74, er_y, 0.10, 0.125)
                d_ar2 = sd_capsule(tx, ty, z, 0.74, er_y, 0.10, 0.80, -0.34, 0.18, 0.11)
                d_hr = sd_sphere(tx, ty, z, 0.80, -0.37, 0.20, 0.12)
            d_ar = smin(smin(d_ar1, d_ar2, 0.06), d_hr, 0.04)

            d_skin = np.minimum(d_head, np.minimum(d_al, d_ar))
            tex = np.clip(0.5 + 0.5 * fbm_3d(px * 4.5, y * 4.5, z * 4.5), 0.0, 1.0)
            mats = (
                0.10 + 0.10 * tex,
                0.56 + 0.18 * tex,
                0.10 + 0.06 * tex,
                np.full_like(px, 52.0),
                np.full_like(px, 0.62),
                np.full_like(px, 0.06),
            )
            d = d_skin

            # Broad athletic royal-blue tunic torso with connected shoulder caps that move with arms!
            d_chest = sd_ellipsoid(tx, ty, z, 0.0, -0.02, 0.0, 0.44, 0.40, 0.34)
            d_sh_l = sd_sphere(tx, ty, z, -0.42, sh_l_y, 0.02, 0.19)
            d_sh_r = sd_sphere(tx, ty, z, 0.42, sh_r_y, 0.02, 0.19)
            d_torso = smin(d_chest, np.minimum(d_sh_l, d_sh_r), 0.10)
            d, mats = pick_mat(d, mats, d_torso, 0.09, 0.28, 0.78, 42.0, 0.50, 0.10)

            # Golden belt + buckle
            d_belt = sd_cylinder_z(tx, ty, z, 0.0, -0.22, 0.0, 0.43, 0.34)
            d_belt = np.maximum(d_belt, np.abs(ty + 0.22) - 0.072)
            d_buckle = sd_round_box(tx, ty, z, 0.0, -0.22, 0.35, 0.10, 0.085, 0.045, 0.02)
            d, mats = pick_mat(d, mats, np.minimum(d_belt, d_buckle), 0.90, 0.64, 0.10, 108.0, 1.15, 0.90)

            # Wide dynamic athletic leg stance planted firmly on floor (y = -0.97!)
            d_ll1 = sd_capsule(px, y, z, -0.22, -0.34, 0.02, -0.40, -0.64 + leg_l_y * 0.6, 0.10, 0.145)
            d_ll2 = sd_capsule(px, y, z, -0.40, -0.64 + leg_l_y * 0.6, 0.10, -0.48, -0.88 + leg_l_y, 0.08, 0.135)
            d_fl = sd_ellipsoid(px, y, z, -0.54, -0.90 + leg_l_y, 0.18, 0.20, 0.10, 0.22)

            d_lr1 = sd_capsule(px, y, z, 0.22, -0.34, 0.02, 0.40, -0.64 + leg_r_y * 0.6, 0.10, 0.145)
            d_lr2 = sd_capsule(px, y, z, 0.40, -0.64 + leg_r_y * 0.6, 0.10, 0.48, -0.88 + leg_r_y, 0.08, 0.135)
            d_fr = sd_ellipsoid(px, y, z, 0.54, -0.90 + leg_r_y, 0.18, 0.20, 0.10, 0.22)

            d_leg_l = smin(smin(d_ll1, d_ll2, 0.06), d_fl, 0.05)
            d_leg_r = smin(smin(d_lr1, d_lr2, 0.06), d_fr, 0.05)
            d, mats = pick_mat(d, mats, np.minimum(d_leg_l, d_leg_r), 0.06, 0.18, 0.52, 62.0, 0.70, 0.15)

            # Glossy 3D eyeballs in head-local coordinates
            d_el = sd_sphere(hx, ty, hz, -0.17, 0.68, 0.32, 0.13)
            d_er = sd_sphere(hx, ty, hz, 0.17, 0.68, 0.32, 0.13)
            d_eyes = np.minimum(d_el, d_er)
            pl = (hx + 0.17) ** 2 + (ty - 0.67) ** 2 < 0.052 ** 2
            pr = (hx - 0.17) ** 2 + (ty - 0.67) ** 2 < 0.052 ** 2
            il = (hx + 0.17) ** 2 + (ty - 0.67) ** 2 < 0.080 ** 2
            ir = (hx - 0.17) ** 2 + (ty - 0.67) ** 2 < 0.080 ** 2
            is_p = (pl | pr) & (hz > 0.28)
            is_i = (il | ir) & (~is_p) & (hz > 0.28)
            er = np.where(is_p, 0.03, np.where(is_i, 0.14, 0.98))
            eg = np.where(is_p, 0.03, np.where(is_i, 0.44, 0.98))
            eb = np.where(is_p, 0.04, np.where(is_i, 0.86, 0.98))
            d, mats = pick_mat(d, mats, d_eyes, er, eg, eb, 150.0, 1.35, 0.05)

            return (d,) + mats
        else:
            # Full-height dynamic side-profile walking hero (head to +0.97, boots to -0.97!)
            d_head = sd_ellipsoid(px, y, z, 0.10, 0.62, 0.04, 0.40, 0.34, 0.34) + scales
            d_snout = sd_ellipsoid(px, y, z, 0.40, 0.54, 0.08, 0.26, 0.17, 0.22) + scales * 0.5
            d_neck = sd_capsule(px, y, z, 0.04, 0.26, 0.02, 0.08, 0.44, 0.04, 0.15)
            d_head = smin(smin(d_head, d_snout, 0.08), d_neck, 0.06)

            # Spiky reptile tail
            d_tail = sd_capsule(px, y, z, -0.26, -0.22, -0.04, -0.82, -0.34, -0.08, 0.105)

            # Swinging front arm with elbow bend + shoulder shift
            sh_fx = 0.06 + stride * 0.22
            el_fx = sh_fx - stride * 0.35
            ha_fx = sh_fx + stride * 0.95
            d_arm1 = sd_capsule(px, y, z, sh_fx, 0.16, 0.28, el_fx, -0.08, 0.32, 0.115)
            d_arm2 = sd_capsule(px, y, z, el_fx, -0.08, 0.32, ha_fx, -0.20, 0.36, 0.105)
            d_arm = smin(d_arm1, d_arm2, 0.05)

            d_arm_back = sd_capsule(px, y, z, -stride * 0.20, 0.14, -0.26, -stride * 0.85, -0.22, -0.30, 0.105)

            d_skin = smin(d_head, d_tail, 0.05)
            d_skin = np.minimum(d_skin, np.minimum(d_arm, d_arm_back))
            tex = np.clip(0.5 + 0.5 * fbm_3d(px * 4.5, y * 4.5, z * 4.5), 0.0, 1.0)
            mats = (
                0.10 + 0.10 * tex,
                0.56 + 0.18 * tex,
                0.10 + 0.06 * tex,
                np.full_like(px, 52.0),
                np.full_like(px, 0.62),
                np.full_like(px, 0.06),
            )
            d = d_skin

            # Forward-leaning athletic blue tunic + moving shoulder cap
            d_chest = sd_ellipsoid(px, y, z, 0.02, -0.02, 0.0, 0.38, 0.40, 0.32)
            d_sh_f = sd_sphere(px, y, z, sh_fx, 0.16, 0.24, 0.17)
            d_torso = smin(d_chest, d_sh_f, 0.08)
            d, mats = pick_mat(d, mats, d_torso, 0.09, 0.28, 0.78, 42.0, 0.50, 0.10)

            # Golden belt
            d_belt = sd_ellipsoid(px, y, z, 0.02, -0.22, 0.0, 0.40, 0.08, 0.34)
            d, mats = pick_mat(d, mats, d_belt, 0.90, 0.64, 0.10, 108.0, 1.15, 0.90)

            # Dynamic striding legs & boots touching y = -0.97!
            knee1_x = stride * 0.65 + 0.10
            knee2_x = -stride * 0.55 + 0.06
            d_l1a = sd_capsule(px, y, z, 0.0, -0.34, 0.13, knee1_x, -0.62, 0.15, 0.135)
            d_l1b = sd_capsule(px, y, z, knee1_x, -0.62, 0.15, stride, -0.88, 0.15, 0.125)
            d_f1 = sd_ellipsoid(px, y, z, stride + 0.13, -0.91, 0.15, 0.22, 0.10, 0.13)

            d_l2a = sd_capsule(px, y, z, 0.0, -0.34, -0.13, knee2_x, -0.62, -0.15, 0.13)
            d_l2b = sd_capsule(px, y, z, knee2_x, -0.62, -0.15, -stride, -0.88, -0.15, 0.12)
            d_f2 = sd_ellipsoid(px, y, z, -stride + 0.13, -0.91, -0.15, 0.21, 0.10, 0.125)

            d_leg1 = smin(smin(d_l1a, d_l1b, 0.05), d_f1, 0.05)
            d_leg2 = smin(smin(d_l2a, d_l2b, 0.05), d_f2, 0.05)
            d, mats = pick_mat(d, mats, np.minimum(d_leg1, d_leg2), 0.06, 0.18, 0.52, 62.0, 0.70, 0.15)

            # Glossy side-profile eye
            d_eye = sd_sphere(px, y, z, 0.28, 0.70, 0.23, 0.13)
            is_p = (px - 0.33) ** 2 + (y - 0.69) ** 2 < 0.052 ** 2
            is_i = ((px - 0.33) ** 2 + (y - 0.69) ** 2 < 0.080 ** 2) & (~is_p)
            er = np.where(is_p, 0.03, np.where(is_i, 0.14, 0.98))
            eg = np.where(is_p, 0.03, np.where(is_i, 0.44, 0.98))
            eb = np.where(is_p, 0.04, np.where(is_i, 0.86, 0.98))
            d, mats = pick_mat(d, mats, d_eye, er, eg, eb, 150.0, 1.35, 0.05)

            return (d,) + mats

    return render_sdf_scene(scene, steps=54)


def main():
    jobs = [
        ("rock.png", render_rock),
        ("safe.png", render_safe),
        ("key.png", render_key),
        ("diamond.png", render_diamond),
        ("egg.png", lambda: render_egg(False)),
        ("egg_cracked.png", lambda: render_egg(True)),
        ("monster_standing.png", lambda: render_monster("stand")),
        ("monster_left_hand.png", lambda: render_monster("left")),
        ("monster_right_hand.png", lambda: render_monster("right")),
        ("repton_stand.png", lambda: render_repton("stand")),
        ("repton_stand_look_right.png", lambda: render_repton("look_r")),
        ("repton_stand_look_left.png", lambda: render_repton("look_l")),
        ("repton_climb_left.png", lambda: render_repton("climb_l")),
        ("repton_climb_right.png", lambda: render_repton("climb_r")),
        ("repton_walk_right_1.png", lambda: render_repton("walk_r_1")),
        ("repton_walk_right_2.png", lambda: render_repton("walk_r_2")),
        ("repton_walk_right_3.png", lambda: render_repton("walk_r_3")),
        ("repton_walk_right_4.png", lambda: render_repton("walk_r_4")),
        ("repton_walk_left_1.png", lambda: render_repton("walk_l_1")),
        ("repton_walk_left_2.png", lambda: render_repton("walk_l_2")),
        ("repton_walk_left_3.png", lambda: render_repton("walk_l_3")),
        ("repton_walk_left_4.png", lambda: render_repton("walk_l_4")),
    ]
    for name, fn in jobs:
        img = fn()
        save_3d(img, name)
        print(f"Rendered 3D Blinn-Phong sprite: {name}")
    print(f"Done: {len(jobs)} 3D Blinn-Phong sprites updated in {SPRITES_DIR}")


if __name__ == "__main__":
    main()
