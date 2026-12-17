//! Les loges. Texture coordinates are in world units, including cropped boards.
//! Neither a camera move nor an animation changes the board pattern or Y-sort.
use super::*;

const W: f32 = 84.;
const H: f32 = 108.;
const FOOT: f32 = 104.;
pub(crate) const CONTACT: f32 = FOOT - 66.;
const BOARD: u32 = 419;
const ROW: u32 = 33;

fn cell(tier: u8) -> Option<Rect> {
    let index = tier.checked_sub(1).filter(|i| *i < 16)?;
    Some(Rect::new(
        f32::from(index % 4) * W,
        f32::from(index / 4) * H,
        W,
        H,
    ))
}

pub(crate) fn draw_blood_altar(pos: Vec2, tier: u8, textures: &GameTextures, opening: f32) {
    let at = pos - vec2(W * 0.5, FOOT - CONTACT);
    let size = Some(vec2(W, H));
    if let (Some(sheet), Some(source)) = (&textures.lodges, cell(tier)) {
        let draw = |src, colour| {
            draw_texture_ex(
                sheet,
                at.x,
                at.y,
                colour,
                DrawTextureParams {
                    dest_size: size,
                    source: Some(src),
                    ..Default::default()
                },
            );
        };
        draw(source, WHITE);
        // Only the 330 pixels inside the aperture; no covering roof marker,
        // whole-sprite wash, speculative countdown or extra actor.
        if opening > 0. {
            draw(Rect::new(0., H * 4., W, H), Color::new(1., 1., 1., opening));
        }
    } else if let Some(tex) = &textures.altar {
        draw_texture_ex(
            tex,
            at.x,
            at.y,
            WHITE,
            DrawTextureParams {
                dest_size: size,
                ..Default::default()
            },
        );
    } else {
        draw_rectangle(
            pos.x - 33.,
            pos.y - 29.,
            66.,
            67.,
            Color::from_hex(0x70606b),
        );
    }
}

fn hash(i: u32) -> u32 {
    let mut n = i.wrapping_mul(2_654_435_769) ^ 0x2a7b_11c5;
    n ^= n >> 17;
    n = n.wrapping_mul(2_246_822_519);
    n ^ (n >> 13)
}

// Walk integer origins from world zero. Invisible rows skip the column loop;
// every visible board contributes exactly one quad, all using one texture.
// Atlas has 24 boards; never stretch the seam, crop right and bottom instead.
fn visit_boards(map: Vec2, min: Vec2, max: Vec2, mut visit: impl FnMut(Vec2, Rect)) {
    let limit = max.min(map);
    let mut y = 0.;
    let mut row = 0;
    while y < limit.y {
        let seed = hash(row);
        let h = (24. + (seed % 10) as f32).min(map.y - y);
        if y + h > min.y {
            let mut x = -((seed / 16 % 236) as f32);
            let mut col = 0;
            while x < limit.x {
                let q = hash(seed.wrapping_add(col));
                let w = 236. + (q % 184) as f32;
                if x + w > min.x {
                    let left = x.max(0.);
                    let width = (x + w).min(map.x) - left;
                    let cut = (q >> 15) % 24;
                    let u = (cut % 4 * BOARD) as f32 + (left - x);
                    let v = (cut / 4 * ROW) as f32;
                    visit(vec2(left, y), Rect::new(u, v, width, h));
                }
                x += w;
                col += 1;
            }
        }
        y += h;
        row += 1;
    }
}

pub(super) fn parquet(texture: &Texture2D, map: Vec2, min: Vec2, max: Vec2) {
    visit_boards(map, min, max, |pos, source| {
        draw_texture_ex(
            texture,
            pos.x,
            pos.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(source.w, source.h)),
                source: Some(source),
                ..Default::default()
            },
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heroes_have_no_lodge_or_adjacent_atlas_cell() {
        assert_eq!(cell(0), None);
        for tier in 1..=16 {
            let r = cell(tier).unwrap();
            assert!(r.x >= 0. && r.y >= 0. && r.right() <= W * 4. && r.bottom() <= H * 4.);
            assert_eq!(r.w * 0.5, 42.);
            assert_eq!(FOOT - CONTACT, 66.);
        }
        assert_eq!(cell(17), None);
        assert_eq!(cell(18), None);
        assert_eq!(cell(255), None);
    }

    #[test]
    fn parquet_covers_every_row_without_cracks_or_overlap_and_stays_world_locked() {
        let map = vec2(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT);
        let mut x = 0.;
        let mut y = 0.;
        let mut count = 0;
        let mut lengths = std::collections::BTreeSet::new();
        let mut heights = std::collections::BTreeSet::new();
        let mut reference = Vec::new();
        let min = map * 0.5 - vec2(1600., 900.) + Vec2::splat(0.49);
        let max = min + vec2(3200., 1800.);
        visit_boards(map, Vec2::ZERO, map, |p, src| {
            assert_eq!(p, vec2(x, y));
            assert!(src.w > 0. && src.h > 0.);
            assert!(src.x % 419. + src.w <= 419. && src.y % 33. + src.h <= 33.);
            if x > 0. && x + src.w < map.x {
                assert!((236.0..=419.0).contains(&src.w));
                lengths.insert(src.w as u32);
            }
            if y + src.h < map.y {
                assert!((24.0..=33.0).contains(&src.h));
                heights.insert(src.h as u32);
            }
            if x < max.x && y < max.y && x + src.w > min.x && y + src.h > min.y {
                reference.push((p, src));
            }
            x += src.w;
            if x == map.x {
                x = 0.;
                y += src.h;
            }
            count += 1;
        });
        assert_eq!((x, y), (0., map.y));
        assert_eq!((lengths.len(), heights.len()), (184, 10));
        let mut cropped = Vec::new();
        visit_boards(map, min, max, |p, src| cropped.push((p, src)));
        assert_eq!(reference, cropped);
        println!(
            "{count} boards, {} submitted in the centre at 0.40×",
            cropped.len()
        );
    }
}
