//! Fotogramas RGBA en coma flotante con alfa premultiplicado.

use rayon::prelude::*;

pub type Px = [f32; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<Px>,
}

impl Frame {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![[0.0; 4]; (width * height) as usize],
        }
    }

    pub fn filled(width: u32, height: u32, c: Px) -> Self {
        let p = [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]];
        Self {
            width,
            height,
            data: vec![p; (width * height) as usize],
        }
    }

    /// Desde RGBA8 (sin premultiplicar).
    pub fn from_rgba8(width: u32, height: u32, bytes: &[u8]) -> Self {
        let data = bytes
            .par_chunks_exact(4)
            .map(|p| {
                let a = p[3] as f32 / 255.0;
                [
                    p[0] as f32 / 255.0 * a,
                    p[1] as f32 / 255.0 * a,
                    p[2] as f32 / 255.0 * a,
                    a,
                ]
            })
            .collect();
        Self {
            width,
            height,
            data,
        }
    }

    /// A RGBA8 (sin premultiplicar).
    pub fn to_rgba8(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.data.len() * 4];
        out.par_chunks_exact_mut(4)
            .zip(self.data.par_iter())
            .for_each(|(o, p)| {
                let a = p[3].clamp(0.0, 1.0);
                let inv = if a > 1e-6 { 1.0 / a } else { 0.0 };
                for i in 0..3 {
                    o[i] = ((p[i] * inv).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
                o[3] = (a * 255.0 + 0.5) as u8;
            });
        out
    }

    /// A RGB8 opaco sobre `bg` (para codificar).
    pub fn to_rgb8_over(&self, bg: [f32; 3]) -> Vec<u8> {
        let mut out = vec![0u8; self.data.len() * 3];
        out.par_chunks_exact_mut(3)
            .zip(self.data.par_iter())
            .for_each(|(o, p)| {
                let ia = 1.0 - p[3].clamp(0.0, 1.0);
                for i in 0..3 {
                    o[i] = ((p[i] + bg[i] * ia).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            });
        out
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Px {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return [0.0; 4];
        }
        self.data[(y as u32 * self.width + x as u32) as usize]
    }

    #[inline]
    pub fn get_clamped(&self, x: i32, y: i32) -> Px {
        let x = x.clamp(0, self.width as i32 - 1);
        let y = y.clamp(0, self.height as i32 - 1);
        self.data[(y as u32 * self.width + x as u32) as usize]
    }

    /// Muestreo bilineal en coordenadas de píxel (centro del píxel en +0.5).
    #[inline]
    pub fn sample(&self, x: f32, y: f32) -> Px {
        let x = x - 0.5;
        let y = y - 0.5;
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let (x0, y0) = (x0 as i32, y0 as i32);
        let a = self.get_clamped(x0, y0);
        let b = self.get_clamped(x0 + 1, y0);
        let c = self.get_clamped(x0, y0 + 1);
        let d = self.get_clamped(x0 + 1, y0 + 1);
        let mut o = [0.0; 4];
        for i in 0..4 {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bot = c[i] + (d[i] - c[i]) * fx;
            o[i] = top + (bot - top) * fy;
        }
        o
    }

    /// Reduce a la mitad (o al tamaño pedido) con promedio de caja.
    pub fn resized(&self, w: u32, h: u32) -> Frame {
        if w == self.width && h == self.height {
            return self.clone();
        }
        let sx = self.width as f32 / w as f32;
        let sy = self.height as f32 / h as f32;
        let mut out = Frame::new(w, h);
        out.data
            .par_chunks_mut(w as usize)
            .enumerate()
            .for_each(|(y, row)| {
                for (x, px) in row.iter_mut().enumerate() {
                    if sx > 1.5 || sy > 1.5 {
                        let x0 = (x as f32 * sx) as i32;
                        let y0 = (y as f32 * sy) as i32;
                        let x1 = (((x + 1) as f32 * sx) as i32).max(x0 + 1);
                        let y1 = (((y + 1) as f32 * sy) as i32).max(y0 + 1);
                        let mut acc = [0.0; 4];
                        let mut n = 0.0;
                        for yy in y0..y1 {
                            for xx in x0..x1 {
                                let p = self.get_clamped(xx, yy);
                                for i in 0..4 {
                                    acc[i] += p[i];
                                }
                                n += 1.0;
                            }
                        }
                        *px = acc.map(|v| v / n);
                    } else {
                        *px = self.sample((x as f32 + 0.5) * sx, (y as f32 + 0.5) * sy);
                    }
                }
            });
        out
    }

    /// Mezcla `top` encima con opacidad y modo de fusión.
    pub fn composite(&mut self, top: &Frame, opacity: f32, mode: astrofilm_core::BlendMode) {
        use astrofilm_core::BlendMode::*;
        if opacity <= 0.0 {
            return;
        }
        self.data
            .par_iter_mut()
            .zip(top.data.par_iter())
            .for_each(|(d, s)| {
                let sa = s[3] * opacity;
                if sa <= 0.0 {
                    return;
                }
                let s = [s[0] * opacity, s[1] * opacity, s[2] * opacity, sa];
                match mode {
                    Normal => {
                        for i in 0..4 {
                            d[i] = s[i] + d[i] * (1.0 - sa);
                        }
                    }
                    _ => {
                        let da = d[3];
                        for i in 0..3 {
                            // Colores sin premultiplicar para la fórmula.
                            let sc = s[i] / sa;
                            let dc = if da > 1e-6 { d[i] / da } else { 0.0 };
                            let b = match mode {
                                Add => (sc + dc).min(1.0),
                                Screen => 1.0 - (1.0 - sc) * (1.0 - dc),
                                Multiply => sc * dc,
                                Overlay => {
                                    if dc < 0.5 {
                                        2.0 * sc * dc
                                    } else {
                                        1.0 - 2.0 * (1.0 - sc) * (1.0 - dc)
                                    }
                                }
                                Lighten => sc.max(dc),
                                Darken => sc.min(dc),
                                Normal => sc,
                            };
                            // Fórmula estándar de composición separable.
                            d[i] = sa * da * b + s[i] * (1.0 - da) + d[i] * (1.0 - sa);
                        }
                        d[3] = sa + da * (1.0 - sa);
                    }
                }
            });
    }

    pub fn map_pixels(&mut self, f: impl Fn(Px) -> Px + Sync) {
        self.data.par_iter_mut().for_each(|p| *p = f(*p));
    }

    pub fn lerp(a: &Frame, b: &Frame, t: f32) -> Frame {
        let mut out = a.clone();
        out.data
            .par_iter_mut()
            .zip(b.data.par_iter())
            .for_each(|(o, s)| {
                for i in 0..4 {
                    o[i] += (s[i] - o[i]) * t;
                }
            });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astrofilm_core::BlendMode;

    #[test]
    fn rgba8_roundtrip() {
        let bytes = vec![255, 0, 128, 255, 10, 20, 30, 128];
        let f = Frame::from_rgba8(2, 1, &bytes);
        let back = f.to_rgba8();
        for (a, b) in bytes.iter().zip(back.iter()) {
            assert!((*a as i32 - *b as i32).abs() <= 1);
        }
    }

    #[test]
    fn normal_over() {
        let mut bg = Frame::filled(1, 1, [0.0, 0.0, 1.0, 1.0]);
        let top = Frame::filled(1, 1, [1.0, 0.0, 0.0, 1.0]);
        bg.composite(&top, 0.5, BlendMode::Normal);
        let p = bg.data[0];
        assert!(
            (p[0] - 0.5).abs() < 1e-5 && (p[2] - 0.5).abs() < 1e-5 && (p[3] - 1.0).abs() < 1e-5
        );
    }

    #[test]
    fn multiply_and_screen() {
        let mut a = Frame::filled(1, 1, [0.5, 0.5, 0.5, 1.0]);
        a.composite(
            &Frame::filled(1, 1, [0.5, 0.5, 0.5, 1.0]),
            1.0,
            BlendMode::Multiply,
        );
        assert!((a.data[0][0] - 0.25).abs() < 1e-5);
        let mut b = Frame::filled(1, 1, [0.5, 0.5, 0.5, 1.0]);
        b.composite(
            &Frame::filled(1, 1, [0.5, 0.5, 0.5, 1.0]),
            1.0,
            BlendMode::Screen,
        );
        assert!((b.data[0][0] - 0.75).abs() < 1e-5);
    }

    #[test]
    fn resize_average() {
        let f = Frame::filled(8, 8, [1.0, 0.0, 0.0, 1.0]);
        let r = f.resized(2, 2);
        assert!((r.data[0][0] - 1.0).abs() < 1e-5);
    }
}
