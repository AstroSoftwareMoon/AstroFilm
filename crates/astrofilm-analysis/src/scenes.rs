//! Detección de cambios de plano por diferencia de histogramas.

/// `frames`: miniaturas RGB8 del mismo tamaño muestreadas cada `step` segundos.
/// Devuelve los instantes de corte (s).
pub fn detect(frames: &[Vec<u8>], step: f64, threshold: f32) -> Vec<f64> {
    let hist = |f: &Vec<u8>| -> Vec<f32> {
        let mut h = vec![0f32; 48];
        for p in f.chunks_exact(3) {
            for c in 0..3 {
                h[c * 16 + (p[c] as usize >> 4)] += 1.0;
            }
        }
        let n = (f.len() / 3).max(1) as f32;
        h.iter_mut().for_each(|v| *v /= n);
        h
    };
    let hs: Vec<Vec<f32>> = frames.iter().map(hist).collect();
    let diffs: Vec<f32> = hs
        .windows(2)
        .map(|w| {
            w[0].iter()
                .zip(&w[1])
                .map(|(a, b)| (a - b).abs())
                .sum::<f32>()
                / 6.0
        })
        .collect();
    let mut cuts = Vec::new();
    let mut last = -1.0f64;
    for (i, d) in diffs.iter().enumerate() {
        // Pico local por encima del umbral y de la media cercana.
        let a = i.saturating_sub(3);
        let b = (i + 4).min(diffs.len());
        let local_mean = diffs[a..b].iter().sum::<f32>() / (b - a) as f32;
        let t = (i + 1) as f64 * step;
        if *d > threshold && *d >= local_mean * 1.5 && t - last > 0.5 {
            cuts.push(t);
            last = t;
        }
    }
    cuts
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_cut() {
        let red = vec![200u8, 10, 10].repeat(64);
        let blue = vec![10u8, 10, 200].repeat(64);
        let frames = vec![
            red.clone(),
            red.clone(),
            red.clone(),
            blue.clone(),
            blue.clone(),
            blue,
        ];
        let cuts = super::detect(&frames, 0.5, 0.2);
        assert_eq!(cuts, vec![1.5]);
    }
}
