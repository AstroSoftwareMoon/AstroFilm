//! Títulos y subtítulos con la tipografía Outfit (la de la familia Astro).

use crate::frame::Frame;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use astrofilm_core::{Easing, Rgba, TextAnim, TextStyle, Word};
use std::sync::OnceLock;

static REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Outfit-Medium.ttf");
static BOLD: &[u8] = include_bytes!("../../../assets/fonts/Outfit-Bold.ttf");

fn font(bold: bool) -> &'static FontRef<'static> {
    static R: OnceLock<FontRef<'static>> = OnceLock::new();
    static B: OnceLock<FontRef<'static>> = OnceLock::new();
    if bold {
        B.get_or_init(|| FontRef::try_from_slice(BOLD).expect("Outfit Bold"))
    } else {
        R.get_or_init(|| FontRef::try_from_slice(REGULAR).expect("Outfit Medium"))
    }
}

struct Glyph {
    x: f32,
    y: f32,
    ch: char,
    /// Índice de palabra (para karaoke).
    word: usize,
}

struct Layout {
    glyphs: Vec<Glyph>,
    width: f32,
    height: f32,
    line_h: f32,
}

fn layout(text: &str, size: f32, bold: bool, max_w: f32) -> Layout {
    let f = font(bold).as_scaled(PxScale::from(size));
    let line_h = f.height() + f.line_gap();
    let space = f.h_advance(f.glyph_id(' '));
    let mut lines: Vec<Vec<(String, usize)>> = vec![vec![]];
    let mut widths = vec![0.0f32];
    let word_w = |w: &str| -> f32 {
        let mut x = 0.0;
        let mut prev = None;
        for c in w.chars() {
            let id = f.glyph_id(c);
            if let Some(p) = prev {
                x += f.kern(p, id);
            }
            x += f.h_advance(id);
            prev = Some(id);
        }
        x
    };
    let mut wi = 0;
    for (li, para) in text.split('\n').enumerate() {
        if li > 0 {
            lines.push(vec![]);
            widths.push(0.0);
        }
        for w in para.split_whitespace() {
            let ww = word_w(w);
            let cur = widths.last_mut().unwrap();
            let need = if lines.last().unwrap().is_empty() {
                ww
            } else {
                *cur + space + ww
            };
            if need > max_w && !lines.last().unwrap().is_empty() {
                lines.push(vec![]);
                widths.push(ww);
            } else {
                *widths.last_mut().unwrap() = need;
            }
            lines.last_mut().unwrap().push((w.to_string(), wi));
            wi += 1;
        }
    }
    let width = widths.iter().copied().fold(0.0, f32::max);
    let mut glyphs = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        let mut x = (width - widths[li]) / 2.0;
        let y = li as f32 * line_h + f.ascent();
        for (k, (w, idx)) in line.iter().enumerate() {
            if k > 0 {
                x += space;
            }
            let mut prev = None;
            for c in w.chars() {
                let id = f.glyph_id(c);
                if let Some(p) = prev {
                    x += f.kern(p, id);
                }
                glyphs.push(Glyph {
                    x,
                    y,
                    ch: c,
                    word: *idx,
                });
                x += f.h_advance(id);
                prev = Some(id);
            }
        }
    }
    Layout {
        glyphs,
        width,
        height: lines.len() as f32 * line_h,
        line_h,
    }
}

fn blend_px(frame: &mut Frame, x: i32, y: i32, c: [f32; 3], a: f32) {
    if a <= 0.0 || x < 0 || y < 0 || x >= frame.width as i32 || y >= frame.height as i32 {
        return;
    }
    let p = &mut frame.data[(y as u32 * frame.width + x as u32) as usize];
    for i in 0..3 {
        p[i] = c[i] * a + p[i] * (1.0 - a);
    }
    p[3] = a + p[3] * (1.0 - a);
}

/// Pinta un título en `frame`. `local` es el tiempo dentro del clip y
/// `duration` su duración (para las animaciones). `scale` = salida / proyecto.
pub fn draw_text(
    frame: &mut Frame,
    text: &str,
    style: &TextStyle,
    words: &[Word],
    local: f64,
    duration: f64,
    scale: f32,
) {
    if text.trim().is_empty() {
        return;
    }
    let mut size = style.size * scale;
    let mut alpha = 1.0f32;
    let mut dy = 0.0f32;
    let intro = (local / 0.4).clamp(0.0, 1.0) as f32;
    let outro = ((duration - local) / 0.3).clamp(0.0, 1.0) as f32;
    match style.anim {
        TextAnim::None | TextAnim::Karaoke | TextAnim::Typewriter => {}
        TextAnim::Fade => alpha = intro.min(outro),
        TextAnim::SlideUp => {
            alpha = intro.min(outro);
            dy = (1.0 - Easing::EaseOut.apply(intro)) * 60.0 * scale;
        }
        TextAnim::Pop => {
            let k = Easing::Spring.apply((local / 0.45).clamp(0.0, 1.0) as f32);
            size *= 0.6 + 0.4 * k;
            alpha = intro.min(outro).max(0.0);
        }
    }
    if alpha <= 0.0 || size < 2.0 {
        return;
    }
    let total_chars: usize = text.chars().filter(|c| !c.is_whitespace()).count();
    let visible_chars = if style.anim == TextAnim::Typewriter {
        ((local * 24.0) as usize).min(total_chars)
    } else {
        usize::MAX
    };
    // Palabra activa para karaoke.
    let active_word = if style.anim == TextAnim::Karaoke && !words.is_empty() {
        words
            .iter()
            .position(|w| local >= w.start && local < w.end.max(w.start + 0.05))
            .or_else(|| words.iter().rposition(|w| w.start <= local))
    } else {
        None
    };

    let max_w = frame.width as f32 * 0.86;
    let lay = layout(text, size, style.bold, max_w);
    let ox = (frame.width as f32 - lay.width) / 2.0;
    let oy = (frame.height as f32 * style.y - lay.height / 2.0 + dy)
        .clamp(0.0, (frame.height as f32 - lay.height).max(0.0));
    let f = font(style.bold);
    let ps = PxScale::from(size);

    if let Some(bg) = style.background {
        let pad = size * 0.25;
        let (x0, y0) = ((ox - pad) as i32, (oy - pad * 0.6) as i32);
        let (x1, y1) = (
            (ox + lay.width + pad) as i32,
            (oy + lay.height + pad * 0.6) as i32,
        );
        for y in y0..y1 {
            for x in x0..x1 {
                blend_px(frame, x, y, [bg.0[0], bg.0[1], bg.0[2]], bg.0[3] * alpha);
            }
        }
    }

    let color_at = |x: f32| -> [f32; 3] {
        let c1 = style.color.0;
        match style.color2 {
            Some(Rgba(c2)) => {
                let k = ((x - ox) / lay.width.max(1.0)).clamp(0.0, 1.0);
                [0, 1, 2].map(|i| c1[i] + (c2[i] - c1[i]) * k)
            }
            None => [c1[0], c1[1], c1[2]],
        }
    };

    // Pasadas: sombra, contorno, relleno.
    let passes: Vec<(f32, f32, i32)> = {
        let mut v = Vec::new();
        if style.shadow {
            v.push((size * 0.04, size * 0.05, 0));
        }
        if style.outline > 0.0 {
            v.push((0.0, 0.0, 1));
        }
        v.push((0.0, 0.0, 2));
        v
    };
    let mut drawn = 0usize;
    let mut drawn_per_pass = vec![0usize; passes.len()];
    for (pi, (sx, sy, kind)) in passes.iter().enumerate() {
        drawn = 0;
        for g in &lay.glyphs {
            if drawn >= visible_chars {
                break;
            }
            drawn += 1;
            let glyph = f
                .glyph_id(g.ch)
                .with_scale_and_position(ps, point(ox + g.x + sx, oy + g.y + sy));
            let Some(outlined) = f.outline_glyph(glyph) else {
                continue;
            };
            let b = outlined.px_bounds();
            let fill = match kind {
                0 => [0.0, 0.0, 0.0],
                1 => [
                    style.outline_color.0[0],
                    style.outline_color.0[1],
                    style.outline_color.0[2],
                ],
                _ => {
                    if Some(g.word) == active_word {
                        [1.0, 0.039, 0.627]
                    } else {
                        color_at(b.min.x)
                    }
                }
            };
            let a_mul = match kind {
                0 => 0.55 * alpha,
                1 => style.outline_color.0[3] * alpha,
                _ => style.color.0[3] * alpha,
            };
            if *kind == 1 {
                // Contorno: dibuja el glifo desplazado en un círculo.
                let r = (style.outline * scale).max(1.0);
                let steps = 12;
                for s in 0..steps {
                    let ang = s as f32 / steps as f32 * std::f32::consts::TAU;
                    let (dx, dy) = (
                        (ang.cos() * r).round() as i32,
                        (ang.sin() * r).round() as i32,
                    );
                    outlined.draw(|x, y, cov| {
                        blend_px(
                            frame,
                            b.min.x as i32 + x as i32 + dx,
                            b.min.y as i32 + y as i32 + dy,
                            fill,
                            cov * a_mul,
                        );
                    });
                }
            } else {
                outlined.draw(|x, y, cov| {
                    let fc = if *kind == 2 && style.color2.is_some() && Some(g.word) != active_word
                    {
                        color_at(b.min.x + x as f32)
                    } else {
                        fill
                    };
                    blend_px(
                        frame,
                        b.min.x as i32 + x as i32,
                        b.min.y as i32 + y as i32,
                        fc,
                        cov * a_mul,
                    );
                });
            }
        }
        drawn_per_pass[pi] = drawn;
    }
    let _ = (drawn, lay.line_h);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_something() {
        let mut f = Frame::new(320, 180);
        let style = TextStyle {
            anim: TextAnim::None,
            ..TextStyle::default()
        };
        draw_text(&mut f, "Hola luna", &style, &[], 1.0, 3.0, 0.3);
        let covered = f.data.iter().filter(|p| p[3] > 0.5).count();
        assert!(covered > 50, "{covered}");
    }

    #[test]
    fn wraps_long_text() {
        let l = layout(
            "una frase bastante larga que tiene que partirse en varias líneas",
            40.0,
            true,
            300.0,
        );
        assert!(l.height > 80.0);
        assert!(l.width <= 300.0 + 1.0);
    }
}
