//! Zona de interés para el reencuadre automático (16:9 → 9:16, 1:1…).
//! Combina movimiento entre fotogramas, bordes y un ligero sesgo al centro, y
//! suaviza la trayectoria con un muelle críticamente amortiguado para que la
//! "cámara virtual" no dé tirones.

/// `frames`: miniaturas en escala de grises `w`×`h`, cada `step` s.
/// Devuelve (t, x, y) normalizados.
pub fn track(frames: &[Vec<u8>], w: usize, h: usize, step: f64) -> Vec<(f64, f32, f32)> {
    let mut raw = Vec::with_capacity(frames.len());
    for (i, f) in frames.iter().enumerate() {
        let prev = if i > 0 { Some(&frames[i - 1]) } else { None };
        let (mut sx, mut sy, mut sw) = (0f64, 0f64, 0f64);
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let p = |xx: usize, yy: usize| f[yy * w + xx] as f64;
                let gx = p(x + 1, y) - p(x - 1, y);
                let gy = p(x, y + 1) - p(x, y - 1);
                let edge = (gx * gx + gy * gy).sqrt();
                let motion = prev
                    .map(|q| (p(x, y) - q[y * w + x] as f64).abs())
                    .unwrap_or(0.0);
                let cx = (x as f64 / w as f64 - 0.5) * 2.0;
                let cy = (y as f64 / h as f64 - 0.5) * 2.0;
                let center = 1.0 - 0.35 * (cx * cx + cy * cy);
                let wgt = (edge * 0.4 + motion * 2.0).powf(1.5) * center.max(0.1);
                sx += wgt * x as f64;
                sy += wgt * y as f64;
                sw += wgt;
            }
        }
        let (x, y) = if sw > 1e-6 {
            (sx / sw / w as f64, sy / sw / h as f64)
        } else {
            (0.5, 0.5)
        };
        raw.push((i as f64 * step, x as f32, y as f32));
    }
    smooth(&raw, step)
}

/// Muelle críticamente amortiguado (ida y vuelta para no ir retrasado).
pub fn smooth(raw: &[(f64, f32, f32)], step: f64) -> Vec<(f64, f32, f32)> {
    if raw.is_empty() {
        return vec![];
    }
    let omega = 2.2f32; // rad/s: más bajo = cámara más tranquila
    let dt = step as f32;
    let pass = |pts: Vec<(f64, f32, f32)>| -> Vec<(f64, f32, f32)> {
        let (mut x, mut y) = (pts[0].1, pts[0].2);
        let (mut vx, mut vy) = (0f32, 0f32);
        pts.into_iter()
            .map(|(t, tx, ty)| {
                for (p, v, target) in [(&mut x, &mut vx, tx), (&mut y, &mut vy, ty)] {
                    let f = 1.0 + 2.0 * dt * omega;
                    let oo = omega * omega;
                    let hoo = dt * oo;
                    let hhoo = dt * hoo;
                    let det = 1.0 / (f + hhoo);
                    let ndet = (f * *p + dt * *v + hhoo * target) * det;
                    *v = (*v + hoo * (target - *p)) * det;
                    *p = ndet;
                }
                (t, x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
            })
            .collect()
    };
    let fwd = pass(raw.to_vec());
    let mut rev = fwd.clone();
    rev.reverse();
    let mut back = pass(rev);
    back.reverse();
    back
}

#[cfg(test)]
mod tests {
    #[test]
    fn follows_moving_square() {
        let (w, h) = (64, 36);
        let mut frames = Vec::new();
        for i in 0..20 {
            let mut f = vec![20u8; w * h];
            let x0 = 40 + (i % 2);
            for y in 10..20 {
                for x in x0..x0 + 10 {
                    f[y * w + x] = 240;
                }
            }
            frames.push(f);
        }
        let tr = super::track(&frames, w, h, 0.5);
        let last = tr.last().unwrap();
        assert!(last.1 > 0.6, "{last:?}");
    }
}
