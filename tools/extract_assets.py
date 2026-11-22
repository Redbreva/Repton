#!/usr/bin/env python3
"""Extract byte-exact BBC Micro Repton assets from reference/bbc-micro-repton/*.asm into src/assets.rs."""

import os
import re
import sys

REF_DIR = os.path.join(os.path.dirname(__file__), "..", "reference", "bbc-micro-repton")
OUT_PATH = os.path.join(os.path.dirname(__file__), "..", "src", "assets.rs")


def parse_equb_lines(path):
    """Parse all EQUB lines in an asm file, returning (bytes_list, labels_dict)."""
    data = []
    labels = {}
    with open(path, "r", encoding="utf-8") as f:
        for line in f:
            # Strip comments
            code = line.split(";", 1)[0].strip()
            if not code:
                continue
            if code.startswith("."):
                lbl = code[1:].strip().split()[0]
                labels[lbl] = len(data)
                continue
            m = re.match(r"EQUB\s+(.+)", code, re.IGNORECASE)
            if m:
                vals = m.group(1).split(",")
                for v in vals:
                    v = v.strip()
                    if not v:
                        continue
                    if v.startswith("$") or v.startswith("&"):
                        data.append(int(v[1:], 16))
                    else:
                        data.append(int(v, 10))
    return data, labels


def fmt_u8_array(name, data, cols=16):
    lines = [f"pub const {name}: [u8; {len(data)}] = ["]
    for i in range(0, len(data), cols):
        chunk = ", ".join(f"0x{b:02X}" for b in data[i : i + cols])
        lines.append(f"    {chunk},")
    lines.append("];")
    return "\n".join(lines)


def main():
    # 1. Sprites ($2FC0 - $3FFF, 4160 bytes)
    sprites, sprite_labels = parse_equb_lines(os.path.join(REF_DIR, "repton-sprites.asm"))
    assert len(sprites) == 4160, f"Expected 4160 sprite bytes, got {len(sprites)}"

    # 2. Map objects to tile defs ($4000 - $41FF, 512 bytes)
    obj_tiles, _ = parse_equb_lines(os.path.join(REF_DIR, "repton-map-objects-to-tile-defs.asm"))
    assert len(obj_tiles) == 512, f"Expected 512 object-tile bytes, got {len(obj_tiles)}"

    # 3. Encoded maps ($4200 - $5FFF)
    maps, _ = parse_equb_lines(os.path.join(REF_DIR, "repton-maps.asm"))
    assert len(maps) >= 12 * 640, f"Expected >= 7680 map bytes, got {len(maps)}"

    # 4. Repton logo ($2F00 - $2FBF, 192 bytes)
    logo, _ = parse_equb_lines(os.path.join(REF_DIR, "repton-logo.asm"))
    assert len(logo) == 192, f"Expected 192 logo bytes, got {len(logo)}"

    # 5. Repton has been finished ($2700 - $29FF, 768 bytes)
    finished, _ = parse_equb_lines(os.path.join(REF_DIR, "repton-has-been-finished.asm"))
    assert len(finished) == 768, f"Expected 768 finished bytes, got {len(finished)}"

    # 6. Main music ($0A00 - $0CFF, 768 bytes: 3 channels x 256)
    main_music, mm_labels = parse_equb_lines(os.path.join(REF_DIR, "repton-main-music.asm"))
    assert len(main_music) == 768, f"Expected 768 main music bytes, got {len(main_music)}"

    # 7. Intro music ($2240 - $22FF, 192 bytes: 3 channels x 64)
    intro_music, im_labels = parse_equb_lines(os.path.join(REF_DIR, "repton-music-intro-notes.asm"))
    assert len(intro_music) == 192, f"Expected 192 intro music bytes, got {len(intro_music)}"

    # Verify sprite labels
    expected_labels = [
        "data_tiles",
        "data_tiles_egg",
        "sprite_repton_left_hand_up",
        "sprite_repton_right_hand_up",
        "sprite_repton_moving_r_r_hand_fwd",
        "sprite_repton_moving_r_r_hand_s_fwd",
        "sprite_repton_moving_r_r_hand_s_back",
        "sprite_repton_moving_r_r_hand_back",
        "sprite_repton_moving_l_l_hand_back",
        "sprite_repton_moving_l_l_hand_s_back",
        "sprite_repton_moving_l_l_hand_s_forward",
        "sprite_repton_moving_l_l_hand_forward",
        "sprite_repton_standing",
        "sprite_repton_standing_looking_r",
        "sprite_repton_standing_looking_l",
        "sprite_monster_left_hand_up",
        "sprite_monster_right_hand_up",
        "sprite_explosion_big",
        "sprite_explosion_medium",
        "sprite_explosion_small",
        "sprite_cracked_egg",
        "sprite_monster_standing",
    ]
    for lbl in expected_labels:
        assert lbl in sprite_labels, f"Missing sprite label: {lbl}"

    repton_poses = [
        "sprite_repton_left_hand_up",
        "sprite_repton_right_hand_up",
        "sprite_repton_moving_r_r_hand_fwd",
        "sprite_repton_moving_r_r_hand_s_fwd",
        "sprite_repton_moving_r_r_hand_s_back",
        "sprite_repton_moving_r_r_hand_back",
        "sprite_repton_moving_l_l_hand_back",
        "sprite_repton_moving_l_l_hand_s_back",
        "sprite_repton_moving_l_l_hand_s_forward",
        "sprite_repton_moving_l_l_hand_forward",
        "sprite_repton_standing",
        "sprite_repton_standing_looking_r",
        "sprite_repton_standing_looking_l",
        "sprite_explosion_big",
        "sprite_explosion_medium",
        "sprite_explosion_small",
    ]

    os.makedirs(os.path.dirname(OUT_PATH), exist_ok=True)
    out = []
    out.append("//! Byte-exact BBC Micro Repton assets extracted from `reference/bbc-micro-repton/*.asm`.")
    out.append("//! Generated by `tools/extract_assets.py` — do not edit by hand.")
    out.append("")
    out.append(f"pub const SPRITE_OFFSET_ROCK: usize = 0x{sprite_labels['data_tiles']:04X};")
    out.append(f"pub const SPRITE_OFFSET_EGG: usize = 0x{sprite_labels['data_tiles_egg']:04X};")
    out.append(f"pub const SPRITE_OFFSET_MONSTER_LEFT: usize = 0x{sprite_labels['sprite_monster_left_hand_up']:04X};")
    out.append(f"pub const SPRITE_OFFSET_MONSTER_RIGHT: usize = 0x{sprite_labels['sprite_monster_right_hand_up']:04X};")
    out.append(f"pub const SPRITE_OFFSET_CRACKED_EGG: usize = 0x{sprite_labels['sprite_cracked_egg']:04X};")
    out.append(f"pub const SPRITE_OFFSET_MONSTER_STANDING: usize = 0x{sprite_labels['sprite_monster_standing']:04X};")
    out.append("")
    out.append("pub const REPTON_POSE_OFFSETS: [usize; 16] = [")
    for lbl in repton_poses:
        out.append(f"    0x{sprite_labels[lbl]:04X}, // {lbl}")
    out.append("];")
    out.append("")
    out.append("pub const REPTON_MOVING_LEFT_SPRITES: [usize; 8] = [6, 6, 7, 8, 9, 9, 8, 7];")
    out.append("pub const REPTON_MOVING_RIGHT_SPRITES: [usize; 8] = [2, 2, 3, 4, 5, 5, 4, 3];")
    out.append("pub const REPTON_STANDING_IDLE_SPRITES: [usize; 4] = [10, 11, 10, 12];")
    out.append("")
    out.append("/// BBC MOS ENVELOPE 1: ENVELOPE 1,2,0,0,0,1,2,3,100,1,255,254,126,126")
    out.append("pub const ENVELOPE_1: [u8; 14] = [0x01, 0x02, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x64, 0x01, 0xFF, 0xFE, 0x7E, 0x7E];")
    out.append("")
    out.append("/// Physical colour for logical colour 1 on each of the 12 screens (A-L).")
    out.append("pub const SCREEN_COLOURS: [u8; 12] = [1, 4, 5, 1, 1, 1, 5, 5, 1, 4, 5, 6];")
    out.append("")
    out.append("/// ASCII 0x20..=0x7E -> tile index lookup table ($0E60..$0EBE).")
    out.append("pub const CHAR_LOOKUP: [u8; 95] = [")
    out.append("    0x73, 0xBC, 0xBD, 0x69, 0xBF, 0xBE, 0x75, 0x73,")
    out.append("    0x62, 0x63, 0xC7, 0x73, 0xC3, 0x6C, 0xC2, 0x71,")
    out.append("    0x5C, 0x5D, 0x5E, 0x5F, 0x60, 0x61, 0x84, 0x85,")
    out.append("    0x86, 0x87, 0xC1, 0x6B, 0x66, 0xC6, 0x67, 0x74,")
    out.append("    0x73, 0x88, 0x89, 0x8A, 0x8B, 0x8C, 0x8D, 0x8E,")
    out.append("    0x8F, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96,")
    out.append("    0x97, 0x98, 0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E,")
    out.append("    0x9F, 0xA0, 0xA1, 0xC4, 0x72, 0xC5, 0x70, 0x6C,")
    out.append("    0x76, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8,")
    out.append("    0xA9, 0xAA, 0xAB, 0xAC, 0xAD, 0xAE, 0xAF, 0xB0,")
    out.append("    0xB1, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8,")
    out.append("    0xB9, 0xBA, 0xBB, 0x64, 0x6E, 0x65, 0x6D,")
    out.append("];")
    out.append("")
    out.append("/// Object ID (0..32) -> mini-map tile index ($0EBF..$0EDE).")
    out.append("pub const MINIMAP_CHARS: [u8; 32] = [")
    out.append("    0x64, 0x65, 0x66, 0x67, 0x6A, 0x6B, 0x6D, 0x6E,")
    out.append("    0x6F, 0x11, 0x12, 0x13, 0x14, 0x0D, 0x0F, 0x10,")
    out.append("    0x0E, 0x0C, 0x70, 0x72, 0x75, 0x76, 0x77, 0xBD,")
    out.append("    0x24, 0x25, 0x69, 0xBE, 0xBF, 0xC0, 0xC3, 0x73,")
    out.append("];")
    out.append("")
    out.append("/// Authentic screen passwords (Screens A-L).")
    out.append("pub const PASSWORDS: [&str; 12] = [")
    for pw in [
        "Screen one", "Chameleon", "Terrapin", "Sidewinder",
        "Gecko", "Python", "Salamander", "Iguana",
        "Cuttlefish", "Octopus", "Giant clam", "The kraken",
    ]:
        out.append(f'    "{pw}",')
    out.append("];")
    out.append("")
    out.append(fmt_u8_array("SPRITE_RAM", sprites))
    out.append("")
    out.append(fmt_u8_array("OBJECT_TILES", obj_tiles))
    out.append("")
    out.append(fmt_u8_array("ENCODED_MAPS", maps))
    out.append("")
    out.append(fmt_u8_array("REPTON_LOGO", logo))
    out.append("")
    out.append(fmt_u8_array("FINISHED_GFX", finished))
    out.append("")
    out.append(fmt_u8_array("MAIN_MUSIC_CH1", main_music[0:256]))
    out.append("")
    out.append(fmt_u8_array("MAIN_MUSIC_CH2", main_music[256:512]))
    out.append("")
    out.append(fmt_u8_array("MAIN_MUSIC_CH3", main_music[512:768]))
    out.append("")
    out.append(fmt_u8_array("INTRO_MUSIC_CH1", intro_music[0:64]))
    out.append("")
    out.append(fmt_u8_array("INTRO_MUSIC_CH2", intro_music[64:128]))
    out.append("")
    out.append(fmt_u8_array("INTRO_MUSIC_CH3", intro_music[128:192]))
    out.append("")

    with open(OUT_PATH, "w", encoding="utf-8") as f:
        f.write("\n".join(out))
    print(f"Wrote {OUT_PATH}: sprites={len(sprites)}, obj_tiles={len(obj_tiles)}, maps={len(maps)}, logo={len(logo)}, finished={len(finished)}")


if __name__ == "__main__":
    main()
