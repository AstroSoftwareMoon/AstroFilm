//! Efectos de imagen sobre fotogramas premultiplicados.

use crate::frame::{Frame, Px};
use astrofilm_core::{Effect, Grade, Rgba};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[inline]
fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

#[inline]
fn unpremul(p: Px) -> ([f32; 3], f32) {
    let a = p[3];
    if a <= 1e-6 {
        return ([0.0; 3], 0.0);
    }
    ([p[0] / a, p[1] / a, p[2] / a], a)
}

#[inline]
fn premul(c: [f32; 3], a: f32) -> Px {
    [c[0] * a, c[1] * a, c[2] * a, a]
}

/// Aplica una corrección de color a un color sin premultiplicar.
pub fn grade_color(g: &Grade, c: [f32; 3]) -> [f32; 3] {
    let mut c = c;
    // Exposición.
    let ev = 2f32.powf(g.exposure);
    // Temperatura y matiz como ganancias por canal.
    let wb = [
        1.0 + 0.25 * g.temperature,
        1.0 - 0.12 * g.tint,
        1.0 - 0.25 * g.temperature,
    ];
    let wb = [
        wb[0] * (1.0 + 0.06 * g.tint),
        wb[1],
        wb[2] * (1.0 + 0.06 * g.tint),
    ];
    for i in 0..3 {
        c[i] *= ev * wb[i];
    }
    // Lift / gamma / gain.
    for i in 0..3 {
        let x = c[i];
        let x = g.gain[i] * (x + g.lift[i] * (1.0 - x));
        c[i] = if x > 0.0 {
            x.powf(1.0 / g.gamma[i].max(0.01))
        } else {
            x
        };
    }
    // Sombras y altas luces.
    if g.shadows != 0.0 || g.highlights != 0.0 {
        let l = luma(c).clamp(0.0, 1.0);
        let sh = (1.0 - l).powi(2) * g.shadows * 0.5;
        let hi = l.powi(2) * g.highlights * 0.5;
        for v in &mut c {
            *v += sh + hi;
        }
    }
    // Contraste alrededor de un gris medio.
    if g.contrast != 1.0 {
        let pivot = 0.435;
        for v in &mut c {
            *v = (*v - pivot) * g.contrast + pivot;
        }
    }
    // Saturación y vivacidad.
    let l = luma(c);
    let maxc = c[0].max(c[1]).max(c[2]);
    let minc = c[0].min(c[1]).min(c[2]);
    let sat_now = if maxc > 1e-5 {
        (maxc - minc) / maxc
    } else {
        0.0
    };
    let s = g.saturation * (1.0 + g.vibrance * (1.0 - sat_now));
    for v in &mut c {
        *v = (l + (*v - l) * s).clamp(0.0, 1.0);
    }
    c
}

pub fn apply_grade(f: &mut Frame, g: &Grade) {
    if g.is_identity() {
        return;
    }
    f.map_pixels(|p| {
        let (c, a) = unpremul(p);
        if a == 0.0 {
            return p;
        }
        premul(grade_color(g, c), a)
    });
}

// ---------------------------------------------------------------- LUT 3D

#[derive(Debug, Clone)]
pub struct Lut3d {
    pub size: usize,
    pub data: Vec<[f32; 3]>,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
}

impl Lut3d {
    /// Lee el formato `.cube` de Adobe/Resolve.
    pub fn parse_cube(src: &str) -> Result<Lut3d, String> {
        let mut size = 0usize;
        let mut data = Vec::new();
        let mut dmin = [0.0; 3];
        let mut dmax = [1.0; 3];
        for line in src.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with("TITLE") {
                continue;
            }
            let mut it = l.split_whitespace();
            let first = it.next().unwrap_or_default();
            let nums = |it: std::str::SplitWhitespace| -> Vec<f32> {
                it.filter_map(|x| x.parse().ok()).collect()
            };
            match first {
                "LUT_3D_SIZE" => {
                    size = it
                        .next()
                        .and_then(|x| x.parse().ok())
                        .ok_or("tamaño inválido")?
                }
                "LUT_1D_SIZE" => return Err("solo se admiten LUT 3D".into()),
                "DOMAIN_MIN" => {
                    let v = nums(it);
                    if v.len() == 3 {
                        dmin = [v[0], v[1], v[2]];
                    }
                }
                "DOMAIN_MAX" => {
                    let v = nums(it);
                    if v.len() == 3 {
                        dmax = [v[0], v[1], v[2]];
                    }
                }
                _ => {
                    let r: f32 = first
                        .parse()
                        .map_err(|_| format!("línea no reconocida: {l}"))?;
                    let v = nums(it);
                    if v.len() != 2 {
                        return Err(format!("línea incompleta: {l}"));
                    }
                    data.push([r, v[0], v[1]]);
                }
            }
        }
        if size < 2 || data.len() != size * size * size {
            return Err(format!(
                "se esperaban {} entradas y hay {}",
                size * size * size,
                data.len()
            ));
        }
        Ok(Lut3d {
            size,
            data,
            domain_min: dmin,
            domain_max: dmax,
        })
    }

    #[inline]
    fn at(&self, r: usize, g: usize, b: usize) -> [f32; 3] {
        // En .cube el rojo varía más rápido.
        self.data[r + g * self.size + b * self.size * self.size]
    }

    /// Interpolación trilineal.
    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let n = (self.size - 1) as f32;
        let mut idx = [0usize; 3];
        let mut fr = [0f32; 3];
        for i in 0..3 {
            let v = ((c[i] - self.domain_min[i]) / (self.domain_max[i] - self.domain_min[i]))
                .clamp(0.0, 1.0)
                * n;
            let f = v.floor().min(n - 1.0);
            idx[i] = f as usize;
            fr[i] = v - f;
        }
        let (r, g, b) = (idx[0], idx[1], idx[2]);
        let mut out = [0.0; 3];
        for k in 0..3 {
            let c000 = self.at(r, g, b)[k];
            let c100 = self.at(r + 1, g, b)[k];
            let c010 = self.at(r, g + 1, b)[k];
            let c110 = self.at(r + 1, g + 1, b)[k];
            let c001 = self.at(r, g, b + 1)[k];
            let c101 = self.at(r + 1, g, b + 1)[k];
            let c011 = self.at(r, g + 1, b + 1)[k];
            let c111 = self.at(r + 1, g + 1, b + 1)[k];
            let c00 = c000 + (c100 - c000) * fr[0];
            let c10 = c010 + (c110 - c010) * fr[0];
            let c01 = c001 + (c101 - c001) * fr[0];
            let c11 = c011 + (c111 - c011) * fr[0];
            let c0 = c00 + (c10 - c00) * fr[1];
            let c1 = c01 + (c11 - c01) * fr[1];
            out[k] = c0 + (c1 - c0) * fr[2];
        }
        out
    }
}

fn lut_cache() -> &'static Mutex<HashMap<PathBuf, Option<Arc<Lut3d>>>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, Option<Arc<Lut3d>>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

pub fn load_lut(path: &Path) -> Option<Arc<Lut3d>> {
    let mut c = lut_cache().lock().ok()?;
    c.entry(path.to_path_buf())
        .or_insert_with(|| {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|s| Lut3d::parse_cube(&s).ok())
                .map(Arc::new)
        })
        .clone()
}

// ---------------------------------------------------------------- desenfoque

fn box_blur_h(src: &Frame, dst: &mut Frame, r: i32) {
    let w = src.width as i32;
    dst.data
        .par_chunks_mut(w as usize)
        .enumerate()
        .for_each(|(y, row)| {
            let y = y as i32;
            let mut acc = [0f32; 4];
            let n = (2 * r + 1) as f32;
            for x in -r..=r {
                let p = src.get_clamped(x, y);
                for i in 0..4 {
                    acc[i] += p[i];
                }
            }
            for x in 0..w {
                row[x as usize] = acc.map(|v| v / n);
                let add = src.get_clamped(x + r + 1, y);
                let sub = src.get_clamped(x - r, y);
                for i in 0..4 {
                    acc[i] += add[i] - sub[i];
                }
            }
        });
}

fn transpose(f: &Frame) -> Frame {
    let (w, h) = (f.width as usize, f.height as usize);
    let mut out = Frame::new(f.height, f.width);
    out.data.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
        for (y, px) in col.iter_mut().enumerate() {
            *px = f.data[y * w + x];
        }
    });
    out
}

/// Desenfoque casi gaussiano (tres pasadas de caja, separable).
pub fn blur(f: &mut Frame, radius: f32) {
    if radius < 0.5 || f.width < 2 || f.height < 2 {
        return;
    }
    let r = ((radius / 1.7).round() as i32).max(1);
    let mut tmp = Frame::new(f.width, f.height);
    for _ in 0..3 {
        box_blur_h(f, &mut tmp, r);
        std::mem::swap(f, &mut tmp);
    }
    let mut t = transpose(f);
    let mut tmp2 = Frame::new(t.width, t.height);
    for _ in 0..3 {
        box_blur_h(&t, &mut tmp2, r);
        std::mem::swap(&mut t, &mut tmp2);
    }
    *f = transpose(&t);
}

pub fn sharpen(f: &mut Frame, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let mut b = f.clone();
    blur(&mut b, 2.0);
    f.data
        .par_iter_mut()
        .zip(b.data.par_iter())
        .for_each(|(p, q)| {
            for i in 0..3 {
                p[i] = (p[i] + (p[i] - q[i]) * amount * 2.0).clamp(0.0, p[3]);
            }
        });
}

// ---------------------------------------------------------------- croma

fn to_cbcr(c: [f32; 3]) -> (f32, f32) {
    let y = luma(c);
    ((c[2] - y) * 0.5389, (c[0] - y) * 0.6350)
}

pub fn chroma_key(f: &mut Frame, key: Rgba, tolerance: f32, softness: f32, spill: f32) {
    let k = [key.0[0], key.0[1], key.0[2]];
    let (kb, kr) = to_cbcr(k);
    let green_dominant = k[1] >= k[0] && k[1] >= k[2];
    f.map_pixels(|p| {
        let (mut c, a) = unpremul(p);
        if a == 0.0 {
            return p;
        }
        let (cb, cr) = to_cbcr(c);
        let d = ((cb - kb).powi(2) + (cr - kr).powi(2)).sqrt();
        let t0 = tolerance * 0.5;
        let t1 = t0 + softness.max(1e-4) * 0.5;
        let m = ((d - t0) / (t1 - t0)).clamp(0.0, 1.0);
        let m = m * m * (3.0 - 2.0 * m);
        if spill > 0.0 {
            if green_dominant {
                let lim = c[0].max(c[2]);
                if c[1] > lim {
                    c[1] -= (c[1] - lim) * spill;
                }
            } else {
                let lim = c[0].max(c[1]);
                if c[2] > lim {
                    c[2] -= (c[2] - lim) * spill;
                }
            }
        }
        premul(c, a * m)
    });
}

pub fn vignette(f: &mut Frame, amount: f32, softness: f32) {
    let (w, h) = (f.width as f32, f.height as f32);
    let wi = f.width as usize;
    f.data.par_chunks_mut(wi).enumerate().for_each(|(y, row)| {
        for (x, p) in row.iter_mut().enumerate() {
            let dx = (x as f32 + 0.5) / w * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / h * 2.0 - 1.0;
            let d = (dx * dx + dy * dy).sqrt() / std::f32::consts::SQRT_2;
            let inner = 1.0 - softness.clamp(0.01, 1.0);
            let v = ((d - inner * 0.7) / (1.0 - inner * 0.7)).clamp(0.0, 1.0);
            let k = 1.0 - amount * v * v;
            for i in 0..3 {
                p[i] *= k;
            }
        }
    });
}

pub fn color_match(f: &mut Frame, gain: [f32; 3], offset: [f32; 3]) {
    f.map_pixels(|p| {
        let (c, a) = unpremul(p);
        if a == 0.0 {
            return p;
        }
        premul(
            [0, 1, 2].map(|i| (c[i] * gain[i] + offset[i]).clamp(0.0, 1.0)),
            a,
        )
    });
}

pub fn pixelate(f: &mut Frame, size: f32) {
    let s = size.max(1.0) as u32;
    if s <= 1 {
        return;
    }
    let small = f.resized((f.width / s).max(1), (f.height / s).max(1));
    let (sw, sh) = (
        small.width as f32 / f.width as f32,
        small.height as f32 / f.height as f32,
    );
    let w = f.width as usize;
    f.data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, p) in row.iter_mut().enumerate() {
            *p = small.get_clamped((x as f32 * sw) as i32, (y as f32 * sh) as i32);
        }
    });
}

pub fn chromatic(f: &mut Frame, amount: f32) {
    let src = f.clone();
    let w = f.width as usize;
    let cx = f.width as f32 / 2.0;
    f.data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, p) in row.iter_mut().enumerate() {
            let k = ((x as f32 - cx) / cx).abs();
            let off = amount * (0.4 + k);
            let r = src.sample(x as f32 + 0.5 + off, y as f32 + 0.5);
            let b = src.sample(x as f32 + 0.5 - off, y as f32 + 0.5);
            p[0] = r[0];
            p[2] = b[2];
            p[3] = p[3].max(r[3]).max(b[3]);
        }
    });
}

#[inline]
fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h =
        x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ seed.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

pub fn grain(f: &mut Frame, amount: f32, t: f64) {
    let seed = (t * 24.0) as u32;
    let w = f.width as usize;
    f.data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, p) in row.iter_mut().enumerate() {
            let n = (hash(x as u32, y as u32, seed) - 0.5) * amount * p[3];
            for i in 0..3 {
                p[i] = (p[i] + n).clamp(0.0, p[3]);
            }
        }
    });
}

pub fn mirror(f: &mut Frame, horizontal: bool, vertical: bool) {
    let src = f.clone();
    let (w, h) = (f.width as i32, f.height as i32);
    f.data
        .par_chunks_mut(w as usize)
        .enumerate()
        .for_each(|(y, row)| {
            for (x, p) in row.iter_mut().enumerate() {
                let sx = if horizontal {
                    w - 1 - x as i32
                } else {
                    x as i32
                };
                let sy = if vertical { h - 1 - y as i32 } else { y as i32 };
                *p = src.get(sx, sy);
            }
        });
}

/// Aplica un efecto. `scale` convierte píxeles del proyecto a píxeles de salida.
pub fn apply_effect(f: &mut Frame, e: &Effect, local_t: f64, abs_t: f64, scale: f32) {
    match e {
        Effect::Grade(g) => apply_grade(f, g),
        Effect::Lut { path, strength } => {
            if let Some(lut) = load_lut(path) {
                let s = strength.clamp(0.0, 1.0);
                f.map_pixels(|p| {
                    let (c, a) = unpremul(p);
                    if a == 0.0 {
                        return p;
                    }
                    let l = lut.apply(c);
                    premul([0, 1, 2].map(|i| c[i] + (l[i] - c[i]) * s), a)
                });
            }
        }
        Effect::Blur { radius } => blur(f, radius.at(local_t) * scale),
        Effect::Sharpen { amount } => sharpen(f, *amount),
        Effect::ChromaKey {
            color,
            tolerance,
            softness,
            spill,
        } => chroma_key(f, *color, *tolerance, *softness, *spill),
        Effect::Vignette { amount, softness } => vignette(f, *amount, *softness),
        Effect::ColorMatch { gain, offset } => color_match(f, *gain, *offset),
        Effect::Pixelate { size } => pixelate(f, size * scale),
        Effect::Chromatic { amount } => chromatic(f, amount * scale),
        Effect::Grain { amount } => grain(f, *amount, abs_t),
        Effect::Mirror {
            horizontal,
            vertical,
        } => mirror(f, *horizontal, *vertical),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_grade_is_noop() {
        let g = Grade::default();
        let c = grade_color(&g, [0.2, 0.5, 0.9]);
        assert!(
            (c[0] - 0.2).abs() < 1e-5 && (c[1] - 0.5).abs() < 1e-5 && (c[2] - 0.9).abs() < 1e-5
        );
    }

    #[test]
    fn bw_grade_desaturates() {
        let g = Grade {
            saturation: 0.0,
            ..Grade::default()
        };
        let c = grade_color(&g, [1.0, 0.0, 0.0]);
        assert!((c[0] - c[1]).abs() < 1e-5 && (c[1] - c[2]).abs() < 1e-5);
    }

    #[test]
    fn identity_lut() {
        let mut s = String::from("LUT_3D_SIZE 2\n");
        for b in 0..2 {
            for g in 0..2 {
                for r in 0..2 {
                    s.push_str(&format!("{r} {g} {b}\n"));
                }
            }
        }
        let lut = Lut3d::parse_cube(&s).unwrap();
        let c = lut.apply([0.25, 0.5, 0.75]);
        assert!(
            (c[0] - 0.25).abs() < 1e-5 && (c[1] - 0.5).abs() < 1e-5 && (c[2] - 0.75).abs() < 1e-5
        );
    }

    #[test]
    fn green_screen_becomes_transparent() {
        let mut f = Frame::filled(2, 1, [0.0, 1.0, 0.0, 1.0]);
        f.data[1] = [1.0, 0.2, 0.2, 1.0];
        chroma_key(&mut f, Rgba([0.0, 1.0, 0.0, 1.0]), 0.2, 0.1, 0.5);
        assert!(f.data[0][3] < 0.01);
        assert!(f.data[1][3] > 0.99);
    }

    #[test]
    fn blur_preserves_flat_color() {
        let mut f = Frame::filled(16, 16, [0.3, 0.6, 0.9, 1.0]);
        blur(&mut f, 6.0);
        let p = f.data[8 * 16 + 8];
        assert!((p[1] - 0.6).abs() < 1e-4);
    }
}
