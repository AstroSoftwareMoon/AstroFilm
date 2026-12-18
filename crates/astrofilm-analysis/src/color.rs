//! Igualar color entre planos (transferencia de media y desviación por canal,
//! al estilo Reinhard) y estadísticas de imagen.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub mean: [f32; 3],
    pub std: [f32; 3],
}

pub fn stats(rgb8: &[u8]) -> Stats {
    let n = (rgb8.len() / 3).max(1) as f64;
    let mut m = [0f64; 3];
    for p in rgb8.chunks_exact(3) {
        for c in 0..3 {
            m[c] += p[c] as f64 / 255.0;
        }
    }
    let m = m.map(|v| v / n);
    let mut v = [0f64; 3];
    for p in rgb8.chunks_exact(3) {
        for c in 0..3 {
            v[c] += (p[c] as f64 / 255.0 - m[c]).powi(2);
        }
    }
    Stats {
        mean: m.map(|x| x as f32),
        std: v.map(|x| (x / n).sqrt() as f32),
    }
}

/// Ganancia y desplazamiento por canal para que `target` se parezca a `reference`.
pub fn match_stats(target: Stats, reference: Stats, strength: f32) -> ([f32; 3], [f32; 3]) {
    let mut gain = [1.0; 3];
    let mut off = [0.0; 3];
    for c in 0..3 {
        let g = (reference.std[c] / target.std[c].max(1e-3)).clamp(0.5, 2.0);
        let o = reference.mean[c] - g * target.mean[c];
        gain[c] = 1.0 + (g - 1.0) * strength;
        off[c] = o * strength;
    }
    (gain, off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_moves_mean() {
        let dark: Vec<u8> = (0..300)
            .map(|i| (i % 3 * 20 + (i / 3) % 40) as u8)
            .collect();
        let bright: Vec<u8> = dark.iter().map(|v| v.saturating_add(120)).collect();
        let (g, o) = match_stats(stats(&dark), stats(&bright), 1.0);
        let s = stats(&dark);
        for c in 0..3 {
            let new_mean = s.mean[c] * g[c] + o[c];
            assert!((new_mean - stats(&bright).mean[c]).abs() < 0.01);
        }
    }
}
