use crate::display::Level;
use crate::settings::{Animation, Settings};
use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use tiny_skia::{
    FillRule, FilterQuality, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
};

pub const SIZE: u32 = 32;

fn font() -> &'static FontVec {
    static FONT: OnceLock<FontVec> = OnceLock::new();
    FONT.get_or_init(|| {
        let bytes = std::fs::read(crate::os::ICON_FONT).expect("icon font");
        FontVec::try_from_vec(bytes).expect("valid font")
    })
}

fn disc(color: (u8, u8, u8)) -> Pixmap {
    let mut pm = Pixmap::new(SIZE, SIZE).unwrap();
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.0, color.1, color.2, 255);
    paint.anti_alias = true;
    let r = SIZE as f32 / 2.0;
    let path = PathBuilder::from_circle(r, r, r).unwrap();
    pm.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    pm
}

/// White text, centred on its glyph bounds so digits sit in the middle of the disc.
fn draw_text(pm: &mut Pixmap, text: &str, px: f32) {
    let font = font();
    let scaled = font.as_scaled(PxScale::from(px));
    let mut x = 0.0;
    let mut glyphs = Vec::new();
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(o) = font.outline_glyph(id.with_scale_and_position(px, point(x, 0.0))) {
            glyphs.push(o);
        }
        x += scaled.h_advance(id);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for o in &glyphs {
        let b = o.px_bounds();
        (x0, y0) = (x0.min(b.min.x), y0.min(b.min.y));
        (x1, y1) = (x1.max(b.max.x), y1.max(b.max.y));
    }
    let size = SIZE as f32;
    let (dx, dy) = ((size - (x1 - x0)) / 2.0 - x0, (size - (y1 - y0)) / 2.0 - y0);
    let w = SIZE as i32;
    let data = pm.data_mut();
    for o in &glyphs {
        let b = o.px_bounds();
        o.draw(|gx, gy, c| {
            let px = (b.min.x + dx).round() as i32 + gx as i32;
            let py = (b.min.y + dy).round() as i32 + gy as i32;
            if (0..w).contains(&px) && (0..w).contains(&py) {
                let i = (py * w + px) as usize * 4;
                for ch in &mut data[i..i + 4] {
                    // white over a premultiplied pixel
                    *ch = (*ch as f32 * (1.0 - c) + 255.0 * c).round() as u8;
                }
            }
        });
    }
}

/// tiny-skia is premultiplied; tray-icon wants straight RGBA.
/// Also shrinks the frame by `ICON_SCALE`, centred, to match the system's icons.
fn to_rgba(pm: &Pixmap) -> Vec<u8> {
    let s = crate::os::ICON_SCALE;
    let mut out = Pixmap::new(SIZE, SIZE).unwrap();
    let off = SIZE as f32 * (1.0 - s) / 2.0;
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    let t = Transform::from_scale(s, s).post_translate(off, off);
    out.draw_pixmap(0, 0, pm.as_ref(), &paint, t, None);
    out.pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

pub fn number_frame(percent: u8, level: Level, stale: bool) -> Vec<u8> {
    let color = match (stale, level) {
        (true, _) => (0x8A, 0x8A, 0x8A),
        (_, Level::Normal) => (0x4A, 0x4A, 0x4A),
        (_, Level::Warn) => (0xC7, 0x77, 0x00),
        (_, Level::High) => (0xC4, 0x2B, 0x1C),
    };
    let mut pm = disc(color);
    let px = match percent {
        100.. => 17.0,
        10..=99 => 24.0,
        _ => 28.0,
    };
    draw_text(&mut pm, &percent.min(100).to_string(), px);
    to_rgba(&pm)
}

pub fn error_frame() -> Vec<u8> {
    let mut pm = disc((0xC4, 0x2B, 0x1C));
    draw_text(&mut pm, "!", 26.0);
    to_rgba(&pm)
}

fn asterisk() -> Pixmap {
    let mut pm = Pixmap::new(SIZE, SIZE).unwrap();
    let mut paint = Paint::default();
    paint.set_color_rgba8(0xD9, 0x77, 0x57, 255);
    paint.anti_alias = true;
    let stroke = Stroke {
        width: 4.5,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    let (c, r) = (SIZE as f32 / 2.0, SIZE as f32 / 2.0 - 3.0);
    let mut pb = PathBuilder::new();
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let (dx, dy) = (r * a.cos(), r * a.sin());
        pb.move_to(c - dx, c - dy);
        pb.line_to(c + dx, c + dy);
    }
    let path = pb.finish().unwrap();
    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    pm
}

pub fn logo_frame(logo_png: Option<&Path>) -> Vec<u8> {
    let Some(logo) = logo_png.and_then(|p| Pixmap::load_png(p).ok()) else {
        return to_rgba(&asterisk());
    };
    let mut pm = Pixmap::new(SIZE, SIZE).unwrap();
    let t = Transform::from_scale(
        SIZE as f32 / logo.width() as f32,
        SIZE as f32 / logo.height() as f32,
    );
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    pm.draw_pixmap(0, 0, logo.as_ref(), &paint, t, None);
    to_rgba(&pm)
}

pub fn cycle(number: &[u8], logo: &[u8], s: &Settings) -> Vec<(Vec<u8>, Duration)> {
    let hold = Duration::from_secs(s.hold_seconds.into());
    let (n, l) = (number.to_vec(), logo.to_vec());
    match s.animation {
        Animation::Off => vec![(n, hold)],
        Animation::Switch => vec![(n, hold), (l, hold)],
        Animation::Fade => {
            let blend = |from: &[u8], to: &[u8], i: u32| {
                let t = i as f32 / 9.0;
                let f = from
                    .iter()
                    .zip(to)
                    .map(|(a, b)| (*a as f32 * (1.0 - t) + *b as f32 * t).round() as u8)
                    .collect();
                (f, Duration::from_millis(300 / 8))
            };
            let mut v = vec![(n, hold)];
            v.extend((1..=8).map(|i| blend(number, logo, i)));
            v.push((l, hold));
            v.extend((1..=8).map(|i| blend(logo, number, i)));
            v
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(animation: Animation, hold_seconds: u32) -> Settings {
        Settings {
            animation,
            hold_seconds,
            ..Default::default()
        }
    }

    #[test]
    fn frames_have_icon_size() {
        let n = SIZE as usize * SIZE as usize * 4;
        assert_eq!(number_frame(42, Level::Normal, false).len(), n);
        assert_eq!(number_frame(100, Level::High, false).len(), n);
        assert_eq!(error_frame().len(), n);
        assert_eq!(logo_frame(None).len(), n);
    }

    #[test]
    fn level_changes_pixels() {
        assert_ne!(
            number_frame(42, Level::Normal, false),
            number_frame(42, Level::High, false)
        );
    }

    #[test]
    fn cycle_off_is_number_only() {
        let (n, l) = (number_frame(42, Level::Normal, false), logo_frame(None));
        let c = cycle(&n, &l, &settings(Animation::Off, 3));
        assert_eq!(c, vec![(n, Duration::from_secs(3))]);
    }

    #[test]
    fn cycle_switch_alternates() {
        let (n, l) = (number_frame(42, Level::Normal, false), logo_frame(None));
        let c = cycle(&n, &l, &settings(Animation::Switch, 5));
        let five = Duration::from_secs(5);
        assert_eq!(c, vec![(n, five), (l, five)]);
    }

    #[test]
    fn cycle_fade_has_8_blend_frames_each_way() {
        let (n, l) = (number_frame(42, Level::Normal, false), logo_frame(None));
        let c = cycle(&n, &l, &settings(Animation::Fade, 3));
        assert_eq!(c.len(), 18);
        assert_eq!((&c[0].0, c[0].1), (&n, Duration::from_secs(3)));
        assert_eq!((&c[9].0, c[9].1), (&l, Duration::from_secs(3)));
        for i in [1, 8, 10, 17] {
            assert_eq!(c[i].1, Duration::from_millis(37));
        }
        assert!(c[4].0 != n && c[4].0 != l);
        // blends move monotonically from number toward logo, then back
        assert_eq!(c[1].0.len(), n.len());
        assert_ne!(c[1].0, c[8].0);
        assert_eq!(c[10].0.len(), n.len());
    }
}
