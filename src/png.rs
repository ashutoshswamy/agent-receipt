//! The receipt as an image: written as SVG, drawn by resvg, so it looks the same on every system.

use crate::receipt::Line;
use resvg::{tiny_skia::Pixmap, usvg};
use std::fmt::Write;

/// 4:5, which feeds show without cropping.
const SIZE: (f64, f64) = (1080.0, 1350.0);
const PAPER: f64 = 800.0;
const MARGIN: f64 = 56.0;
const TOOTH: f64 = 16.0;
/// Small enough for a full line of `receipt::WIDTH` characters.
const FONT: f64 = 28.0;
const FAMILY: &str = "JetBrains Mono NL";
const FONTS: [&[u8]; 2] =
    [include_bytes!("../fonts/JetBrainsMonoNL-Medium.ttf"), include_bytes!("../fonts/JetBrainsMonoNL-Bold.ttf")];

/// A PNG. `background` is an RGB colour, `seed` varies the barcode.
pub fn render(lines: &[Line], background: [u8; 3], seed: u64) -> Option<Vec<u8>> {
    let svg = draw(lines, background, seed);
    let mut options = usvg::Options::default();
    let fonts = options.fontdb_mut();
    FONTS.iter().for_each(|f| fonts.load_font_data(f.to_vec()));
    // Only a project name can need letters that the built-in font lacks.
    if !svg.is_ascii() {
        fonts.load_system_fonts();
    }
    let tree = usvg::Tree::from_str(&svg, &options).ok()?;
    let mut image = Pixmap::new(SIZE.0 as u32, SIZE.1 as u32)?;
    resvg::render(&tree, usvg::Transform::default(), &mut image.as_mut());
    image.encode_png().ok()
}

fn height(line: &Line) -> f64 {
    match line {
        Line::Title(_) => 78.0,
        Line::Center(_) => 42.0,
        Line::Rule => 36.0,
        Line::Total(..) => 70.0,
        _ => 46.0,
    }
}

fn draw(lines: &[Line], [r, g, b]: [u8; 3], seed: u64) -> String {
    const BARCODE: f64 = 84.0;
    let tall = lines.iter().map(height).sum::<f64>() + BARCODE + 30.0 + 2.0 * MARGIN;
    let (left, top) = ((SIZE.0 - PAPER) / 2.0, (SIZE.1 - tall) / 2.0);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" fill="#211f1c" font-family="{FAMILY}" font-weight="500">
<filter id="shadow" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="20"/></filter>
<rect width="100%" height="100%" fill="rgb({r},{g},{b})"/>
<path d="{}" fill="#000" fill-opacity=".35" filter="url(#shadow)"/>
<path d="{}" fill="#fcfaf4"/>
"##,
        SIZE.0,
        SIZE.1,
        paper(left, top + 14.0, tall),
        paper(left, top, tall),
    );

    let (x, w) = (left + MARGIN, PAPER - 2.0 * MARGIN);
    let mut y = top + MARGIN;
    for line in lines {
        let mut text = |s: &str, anchor: &str, x: f64, size: f64, weight: u32| {
            let s = s.replace('&', "&amp;").replace('<', "&lt;");
            let y = y + size;
            let _ = writeln!(
                svg,
                r#"<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" text-anchor="{anchor}">{s}</text>"#
            );
        };
        match line {
            Line::Title(s) => text(s, "middle", x + w / 2.0, 52.0, 700),
            Line::Center(s) => text(s, "middle", x + w / 2.0, 26.0, 500),
            Line::Pair(label, value) => {
                text(label, "start", x, FONT, 500);
                text(value, "end", x + w, FONT, 500);
            }
            Line::Item(label, tokens, cost) => {
                text(label, "start", x, FONT, 500);
                text(tokens, "end", x + w * 0.66, FONT, 500);
                text(cost, "end", x + w, FONT, 500);
            }
            Line::Total(label, value) => {
                text(label, "start", x, 46.0, 700);
                text(value, "end", x + w, 46.0, 700);
            }
            Line::Rule => {
                let y = y + height(line) / 2.0;
                let _ = writeln!(
                    svg,
                    r##"<path d="M{x} {y}h{w}" stroke="#211f1c" stroke-opacity=".45" stroke-width="2.5" stroke-dasharray="10 8"/>"##
                );
            }
        }
        y += height(line);
    }

    // Decoration only: it encodes nothing.
    let mut bits = seed | 1;
    let mut at = x + 70.0;
    while at < x + w - 80.0 {
        bits = bits.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let (bar, gap) = (3.0 + (bits >> 61) as f64, 3.0 + (bits >> 58 & 7) as f64);
        let _ = writeln!(svg, r#"<rect x="{at}" y="{}" width="{bar}" height="{BARCODE}"/>"#, y + 30.0);
        at += bar + gap;
    }
    svg + "</svg>"
}

/// A strip torn off at both ends.
fn paper(left: f64, top: f64, tall: f64) -> String {
    let teeth = (PAPER / TOOTH) as i32;
    let depth = |i: i32| if i % 2 == 0 { 0.0 } else { TOOTH * 0.7 };
    let mut path = format!("M{left} {top}");
    for i in 1..=teeth {
        let _ = write!(path, "L{} {}", left + i as f64 * TOOTH, top + depth(i));
    }
    for i in (0..=teeth).rev() {
        let _ = write!(path, "L{} {}", left + i as f64 * TOOTH, top + tall - depth(i));
    }
    path + "Z"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_text_even_with_markup_or_other_scripts() {
        let image = |project: &str| {
            let png = render(&[Line::Pair("PROJECT", project.into())], [0, 0, 0], 1).unwrap();
            Pixmap::decode_png(&png).unwrap()
        };
        let empty = image("");
        assert_eq!((empty.width(), empty.height()), (1080, 1350));
        for name in ["shop", "a<b>&c", "café"] {
            assert!(image(name) != empty, "{name}");
        }
    }
}
