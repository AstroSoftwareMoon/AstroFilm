//! El compositor: convierte (proyecto, instante) en un fotograma.

use crate::effects;
use crate::frame::{Frame, Px};
use crate::text;
use astrofilm_core::*;
use rayon::prelude::*;
use std::sync::Arc;

/// De dónde salen los fotogramas de los medios (FFmpeg, caché, pruebas…).
pub trait FrameSource: Sync {
    /// Fotograma de `asset` en el tiempo de fuente `t`, a no más de `max_w`×`max_h`.
    fn frame(&self, asset: &MediaAsset, t: f64, max_w: u32, max_h: u32) -> Option<Arc<Frame>>;
}

/// Fuente vacía (todo negro): para títulos y pruebas.
pub struct NoMedia;
impl FrameSource for NoMedia {
    fn frame(&self, _: &MediaAsset, _: f64, _: u32, _: u32) -> Option<Arc<Frame>> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct RenderOptions {
    pub width: u32,
    pub height: u32,
    /// Reencuadre inteligente para formatos de otro aspecto.
    pub reframe: bool,
    /// Ocultar pistas de texto (para miniaturas).
    pub skip_text: bool,
}

impl RenderOptions {
    pub fn for_project(p: &Project, max_w: u32) -> Self {
        let w = p.settings.width.min(max_w).max(16);
        let h = ((w as f64 / p.settings.aspect()).round() as u32).max(16);
        Self {
            width: w & !1,
            height: h & !1,
            reframe: false,
            skip_text: false,
        }
    }

    pub fn for_variant(p: &Project, v: &FormatVariant, max_w: u32) -> Self {
        let w = v.width.min(max_w).max(16);
        let h = ((w as f64 * v.height as f64 / v.width as f64).round() as u32).max(16);
        let _ = p;
        Self {
            width: w & !1,
            height: h & !1,
            reframe: v.reframe,
            skip_text: false,
        }
    }
}

/// Escala de píxeles del proyecto a píxeles de salida.
fn out_scale(p: &Project, o: &RenderOptions) -> f32 {
    // Usamos la dimensión menor para que los títulos se vean igual en vertical.
    let pw = p.settings.width.min(p.settings.height) as f32;
    let ow = o.width.min(o.height) as f32;
    ow / pw
}

/// Interpola la trayectoria de interés de un medio.
fn saliency_at(a: &MediaAsset, t: f64) -> (f32, f32) {
    let s = &a.saliency;
    if s.is_empty() {
        return (0.5, 0.5);
    }
    let i = s.partition_point(|k| k.0 <= t);
    if i == 0 {
        return (s[0].1, s[0].2);
    }
    if i >= s.len() {
        let l = s[s.len() - 1];
        return (l.1, l.2);
    }
    let (a, b) = (s[i - 1], s[i]);
    let k = ((t - a.0) / (b.0 - a.0).max(1e-6)) as f32;
    (a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k)
}

/// Dibuja un fotograma fuente en `layer` aplicando la transformación del clip.
fn place(
    layer: &mut Frame,
    src: &Frame,
    clip: &Clip,
    local: f64,
    scale: f32,
    focus: Option<(f32, f32)>,
) {
    let tr = &clip.transform;
    let (cw, ch) = (layer.width as f32, layer.height as f32);
    let cl = tr.crop_left.clamp(0.0, 0.49) * src.width as f32;
    let cr = src.width as f32 - tr.crop_right.clamp(0.0, 0.49) * src.width as f32;
    let ct = tr.crop_top.clamp(0.0, 0.49) * src.height as f32;
    let cb = src.height as f32 - tr.crop_bottom.clamp(0.0, 0.49) * src.height as f32;
    let (sw, sh) = (src.width as f32, src.height as f32);
    let fill = tr.fill || focus.is_some();
    let fit = if fill {
        (cw / sw).max(ch / sh)
    } else {
        (cw / sw).min(ch / sh)
    };
    let s = fit * tr.scale.at(local).max(0.001);
    let rot = tr.rotation.at(local).to_radians();
    let (sin, cos) = rot.sin_cos();
    let mut cx = cw / 2.0 + tr.x.at(local) * scale;
    let cy = ch / 2.0 + tr.y.at(local) * scale;
    let mut cy2 = cy;
    if let Some((fx, fy)) = focus {
        // Centrar el punto de interés sin dejar bordes.
        let (dw, dh) = (sw * s, sh * s);
        let max_dx = ((dw - cw) / 2.0).max(0.0);
        let max_dy = ((dh - ch) / 2.0).max(0.0);
        cx += ((0.5 - fx) * dw).clamp(-max_dx, max_dx);
        cy2 += ((0.5 - fy) * dh).clamp(-max_dy, max_dy);
    }
    // Caja envolvente en el lienzo.
    let hw = sw * s / 2.0;
    let hh = sh * s / 2.0;
    let corners = [(-hw, -hh), (hw, -hh), (-hw, hh), (hw, hh)]
        .map(|(x, y)| (cx + x * cos - y * sin, cy2 + x * sin + y * cos));
    let minx = corners
        .iter()
        .map(|c| c.0)
        .fold(f32::MAX, f32::min)
        .floor()
        .max(0.0) as usize;
    let maxx = corners
        .iter()
        .map(|c| c.0)
        .fold(f32::MIN, f32::max)
        .ceil()
        .min(cw) as usize;
    let miny = corners
        .iter()
        .map(|c| c.1)
        .fold(f32::MAX, f32::min)
        .floor()
        .max(0.0) as usize;
    let maxy = corners
        .iter()
        .map(|c| c.1)
        .fold(f32::MIN, f32::max)
        .ceil()
        .min(ch) as usize;
    if minx >= maxx || miny >= maxy {
        return;
    }
    let w = layer.width as usize;
    let inv_s = 1.0 / s;
    // Al reducir mucho, pre-escalar evita el aliasing.
    let pre;
    let (src, k) = if s < 0.6 {
        let nw = ((sw * s * 1.25) as u32).max(1);
        let nh = ((sh * s * 1.25) as u32).max(1);
        pre = src.resized(nw, nh);
        (&pre, nw as f32 / sw)
    } else {
        (src, 1.0)
    };
    layer.data[miny * w..maxy * w]
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(yi, row)| {
            let y = (miny + yi) as f32 + 0.5;
            for x in minx..maxx {
                let dx = x as f32 + 0.5 - cx;
                let dy = y - cy2;
                // Rotación inversa.
                let ux = (dx * cos + dy * sin) * inv_s + sw / 2.0;
                let uy = (-dx * sin + dy * cos) * inv_s + sh / 2.0;
                if ux < cl || ux >= cr || uy < ct || uy >= cb {
                    continue;
                }
                let p = src.sample(ux * k, uy * k);
                // Borde suave de medio píxel.
                let edge =
                    ((ux - cl).min(cr - ux).min(uy - ct).min(cb - uy) * s + 0.5).clamp(0.0, 1.0);
                row[x] = p.map(|v| v * edge);
            }
        });
}

/// Pinta un clip (sin opacidad ni mezcla) en una capa del tamaño de salida.
fn render_clip(
    p: &Project,
    clip: &Clip,
    t: f64,
    o: &RenderOptions,
    src: &dyn FrameSource,
    scale: f32,
) -> Option<Frame> {
    let local = clip.local(t);
    let mut layer = Frame::new(o.width, o.height);
    match &clip.source {
        ClipSource::Media { asset } => {
            let a = p.asset(*asset)?;
            if a.kind == MediaKind::Audio {
                return None;
            }
            let st = clip.in_point
                + if clip.reversed {
                    (clip.duration - local) * clip.speed
                } else {
                    local * clip.speed
                };
            let st = st.clamp(0.0, (a.duration - 1e-3).max(0.0));
            let f = src.frame(a, st, o.width.max(o.height), o.width.max(o.height))?;
            let focus = if o.reframe {
                Some(saliency_at(a, st))
            } else {
                None
            };
            place(&mut layer, &f, clip, local, scale, focus);
        }
        ClipSource::Color { color } => {
            layer = Frame::filled(o.width, o.height, color.0);
        }
        ClipSource::Text { text, style, words } => {
            if o.skip_text {
                return None;
            }
            text::draw_text(&mut layer, text, style, words, local, clip.duration, scale);
        }
        ClipSource::Adjustment => return None,
    }
    for e in &clip.effects {
        effects::apply_effect(&mut layer, e, local, t, scale);
    }
    Some(layer)
}

/// Mezcla dos capas para una transición. `a` sale, `b` entra, `k` 0..1.
pub fn transition(kind: TransitionKind, a: &Frame, b: &Frame, k: f32) -> Frame {
    let k = k.clamp(0.0, 1.0);
    let (w, h) = (a.width as usize, a.height as usize);
    let mut out = Frame::new(a.width, a.height);
    match kind {
        TransitionKind::Crossfade => return Frame::lerp(a, b, Easing::EaseInOut.apply(k)),
        TransitionKind::DipToBlack | TransitionKind::DipToWhite => {
            let c = if kind == TransitionKind::DipToBlack {
                0.0
            } else {
                1.0
            };
            let (src, amt) = if k < 0.5 {
                (a, k * 2.0)
            } else {
                (b, (1.0 - k) * 2.0)
            };
            let tint = Frame::filled(a.width, a.height, [c, c, c, 1.0]);
            return Frame::lerp(src, &tint, amt);
        }
        TransitionKind::Blur => {
            let (mut src, amt) = if k < 0.5 {
                (a.clone(), k * 2.0)
            } else {
                (b.clone(), (1.0 - k) * 2.0)
            };
            effects::blur(&mut src, amt * w.min(h) as f32 * 0.06);
            let other = if k < 0.5 { b } else { a };
            let mix = if k < 0.5 { k * 0.6 } else { (1.0 - k) * 0.6 };
            return Frame::lerp(&src, other, mix);
        }
        _ => {}
    }
    let e = Easing::EaseInOut.apply(k);
    out.data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, px) in row.iter_mut().enumerate() {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            *px = match kind {
                TransitionKind::WipeLeft => {
                    let edge = e * (w as f32 + 40.0) - 20.0;
                    let m = ((edge - fx) / 20.0 + 0.5).clamp(0.0, 1.0);
                    mix(a.data[y * w + x], b.data[y * w + x], m)
                }
                TransitionKind::WipeUp => {
                    let edge = (1.0 - e) * (h as f32 + 40.0) - 20.0;
                    let m = ((fy - edge) / 20.0 + 0.5).clamp(0.0, 1.0);
                    mix(a.data[y * w + x], b.data[y * w + x], m)
                }
                TransitionKind::SlideLeft => {
                    let off = e * w as f32;
                    if fx + off < w as f32 {
                        a.sample(fx + off, fy)
                    } else {
                        b.sample(fx + off - w as f32, fy)
                    }
                }
                TransitionKind::Zoom => {
                    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
                    let za = 1.0 + e * 0.6;
                    let zb = 0.7 + e * 0.3;
                    let pa = a.sample(cx + (fx - cx) / za, cy + (fy - cy) / za);
                    let pb = b.sample(cx + (fx - cx) / zb, cy + (fy - cy) / zb);
                    mix(pa, pb, e)
                }
                TransitionKind::Eclipse => {
                    // Una luna creciente que crece desde el centro y se rellena.
                    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
                    let rmax = ((w * w + h * h) as f32).sqrt() / 2.0 + 4.0;
                    let r1 = e * rmax * 1.05;
                    let r2 = r1 * 0.82 * (1.0 - e);
                    let d1 = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                    let (ox, oy) = (cx + r1 * 0.42, cy - r1 * 0.22);
                    let d2 = ((fx - ox).powi(2) + (fy - oy).powi(2)).sqrt();
                    let in1 = ((r1 - d1) / 2.0 + 0.5).clamp(0.0, 1.0);
                    let in2 = ((r2 - d2) / 2.0 + 0.5).clamp(0.0, 1.0);
                    let m = in1 * (1.0 - in2);
                    let mut px = mix(a.data[y * w + x], b.data[y * w + x], m);
                    // Halo magenta en el borde de la luna.
                    let glow = (1.0 - ((d1 - r1).abs() / (6.0 + 10.0 * (1.0 - e)))).clamp(0.0, 1.0)
                        * (1.0 - e)
                        * in1.max(0.3);
                    px[0] = (px[0] + glow * 1.0).min(1.0);
                    px[1] = (px[1] + glow * 0.04).min(1.0);
                    px[2] = (px[2] + glow * 0.63).min(1.0);
                    px[3] = px[3].max(glow);
                    px
                }
                _ => b.data[y * w + x],
            };
        }
    });
    out
}

#[inline]
fn mix(a: Px, b: Px, m: f32) -> Px {
    [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * m)
}

/// Renderiza el proyecto en el instante `t`.
pub fn render(p: &Project, t: f64, o: &RenderOptions, src: &dyn FrameSource) -> Frame {
    let bg = p.settings.background.0;
    let mut canvas = Frame::filled(o.width, o.height, bg);
    let scale = out_scale(p, o);
    // Las pistas se listan de arriba abajo: se pintan al revés.
    for track in p.tracks.iter().rev() {
        if track.hidden || track.kind == TrackKind::Audio {
            continue;
        }
        if o.skip_text && track.kind == TrackKind::Text {
            continue;
        }
        let Some(clip) = track.clip_at(t) else {
            continue;
        };
        let local = clip.local(t);
        let opacity = clip.opacity.at(local).clamp(0.0, 1.0) * clip.fade_factor(t);
        if let ClipSource::Adjustment = clip.source {
            let mut adj = canvas.clone();
            for e in &clip.effects {
                effects::apply_effect(&mut adj, e, local, t, scale);
            }
            canvas = Frame::lerp(&canvas, &adj, opacity);
            continue;
        }
        let Some(mut layer) = render_clip(p, clip, t, o, src, scale) else {
            continue;
        };
        if let Some(tr) = clip.transition_in
            && local < tr.duration
        {
            if let Some(prev) = track
                .clips
                .iter()
                .find(|c| c.id != clip.id && (c.end() - clip.start).abs() < 1e-3)
            {
                // El clip anterior continúa (con sus "colas") durante la transición.
                let mut ext = prev.clone();
                ext.duration = prev.duration + tr.duration;
                ext.fade_out = 0.0;
                if let Some(a) = render_clip(p, &ext, t, o, src, scale) {
                    let k = (local / tr.duration) as f32;
                    layer = transition(tr.kind, &a, &layer, k);
                }
            } else if matches!(
                tr.kind,
                TransitionKind::Crossfade | TransitionKind::DipToBlack
            ) {
                let k = (local / tr.duration) as f32;
                layer.map_pixels(|px| px.map(|v| v * k));
            }
        }
        canvas.composite(&layer, opacity, clip.blend);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Solid;
    impl FrameSource for Solid {
        fn frame(&self, _: &MediaAsset, t: f64, _: u32, _: u32) -> Option<Arc<Frame>> {
            let v = (t / 10.0) as f32;
            Some(Arc::new(Frame::filled(64, 36, [v, 0.5, 1.0 - v, 1.0])))
        }
    }

    fn project() -> (Project, Id, Id) {
        let mut p = Project::new("t");
        p.settings.width = 640;
        p.settings.height = 360;
        let a = p.add_asset(MediaAsset {
            id: 0,
            name: "a".into(),
            path: "a".into(),
            kind: MediaKind::Video,
            duration: 10.0,
            width: 64,
            height: 36,
            fps: 30.0,
            has_audio: false,
            proxy: None,
            beats: vec![],
            bpm: None,
            saliency: vec![],
            words: vec![],
        });
        let c1 = p.append_asset(a, None).unwrap();
        let c2 = p.append_asset(a, None).unwrap();
        (p, c1, c2)
    }

    #[test]
    fn renders_media_full_frame() {
        let (p, _, _) = project();
        let o = RenderOptions::for_project(&p, 320);
        let f = render(&p, 5.0, &o, &Solid);
        assert_eq!((f.width, f.height), (320, 180));
        let c = f.data[(90 * 320 + 160) as usize];
        assert!((c[0] - 0.5).abs() < 0.02 && (c[1] - 0.5).abs() < 0.02);
    }

    #[test]
    fn crossfade_midpoint() {
        let (mut p, _, c2) = project();
        p.set_transition(c2, TransitionKind::Crossfade, 1.0)
            .unwrap();
        let o = RenderOptions::for_project(&p, 160);
        let f = render(&p, 10.5, &o, &Solid);
        let c = f.data[(45 * 160 + 80) as usize];
        // Anterior: t fuente 10.5 → recortado a 9.999 (≈1.0); nuevo: 0.05. Mitad ≈ 0.52.
        assert!(c[0] > 0.3 && c[0] < 0.75, "{c:?}");
    }

    #[test]
    fn all_transitions_render() {
        let a = Frame::filled(32, 18, [1.0, 0.0, 0.0, 1.0]);
        let b = Frame::filled(32, 18, [0.0, 0.0, 1.0, 1.0]);
        for k in TransitionKind::ALL {
            let s = transition(k, &a, &b, 0.0);
            let e = transition(k, &a, &b, 1.0);
            let mid = s.data[9 * 32 + 16];
            let end = e.data[9 * 32 + 16];
            assert!(mid[0] > 0.9, "{k:?} empieza en A: {mid:?}");
            assert!(end[2] > 0.9, "{k:?} acaba en B: {end:?}");
        }
    }

    #[test]
    fn titles_render_on_top() {
        let (mut p, _, _) = project();
        p.add_text(
            "AstroFilm",
            0.0,
            3.0,
            TextStyle {
                anim: TextAnim::None,
                ..TextStyle::astro()
            },
            None,
        )
        .unwrap();
        let o = RenderOptions::for_project(&p, 320);
        let with = render(&p, 1.0, &o, &Solid);
        let without = render(&p, 5.0, &o, &Solid);
        let diff = with
            .data
            .iter()
            .zip(without.data.iter())
            .filter(|(a, b)| (a[1] - b[1]).abs() > 0.2)
            .count();
        assert!(diff > 100);
    }

    #[test]
    fn reframe_vertical_fills() {
        let (p, _, _) = project();
        let v = FormatVariant {
            name: "v".into(),
            width: 1080,
            height: 1920,
            reframe: true,
        };
        let o = RenderOptions::for_variant(&p, &v, 180);
        let f = render(&p, 1.0, &o, &Solid);
        assert!(f.height > f.width);
        // Sin bordes negros: la esquina tiene imagen.
        assert!(
            f.data[0][1] > 0.4,
            "{:?} {}x{}",
            f.data[0],
            f.width,
            f.height
        );
    }
}
