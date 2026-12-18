//! Detección de silencios con histéresis, duración mínima y margen.

#[derive(Debug, Clone, Copy)]
pub struct SilenceOptions {
    /// Umbral en dBFS (por debajo = silencio).
    pub threshold_db: f32,
    /// Duración mínima de un silencio para quitarlo (s).
    pub min_duration: f64,
    /// Margen que se deja a cada lado para no comerse sílabas (s).
    pub padding: f64,
}

impl Default for SilenceOptions {
    fn default() -> Self {
        Self {
            threshold_db: -38.0,
            min_duration: 0.45,
            padding: 0.12,
        }
    }
}

/// Envolvente RMS en dBFS con ventanas de `win` segundos.
pub fn rms_db(mono: &[f32], rate: u32, win: f64) -> Vec<f32> {
    let n = ((rate as f64 * win) as usize).max(1);
    mono.chunks(n)
        .map(|c| {
            let e = c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32;
            10.0 * e.max(1e-12).log10()
        })
        .collect()
}

/// Devuelve tramos silenciosos `(inicio, fin)` en segundos.
pub fn detect(mono: &[f32], rate: u32, o: SilenceOptions) -> Vec<(f64, f64)> {
    let win = 0.02;
    let env = rms_db(mono, rate, win);
    let open = o.threshold_db;
    let close = o.threshold_db + 4.0; // histéresis
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, &db) in env.iter().enumerate() {
        match start {
            None if db < open => start = Some(i),
            Some(s) if db > close => {
                out.push((s as f64 * win, i as f64 * win));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s as f64 * win, env.len() as f64 * win));
    }
    let total = mono.len() as f64 / rate as f64;
    out.into_iter()
        .filter(|(a, b)| b - a >= o.min_duration)
        .map(|(a, b)| {
            let a2 = if a <= 0.0 { 0.0 } else { a + o.padding };
            let b2 = if b >= total - 1e-6 {
                total
            } else {
                b - o.padding
            };
            (a2, b2)
        })
        .filter(|(a, b)| b > a)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_gap_between_tones() {
        let rate = 8000;
        let mut s = Vec::new();
        for i in 0..rate * 3 {
            let t = i as f32 / rate as f32;
            let on = !(1.0..2.0).contains(&t);
            s.push(if on {
                (t * 440.0 * 6.283).sin() * 0.5
            } else {
                0.0005
            });
        }
        let r = detect(&s, rate, SilenceOptions::default());
        assert_eq!(r.len(), 1);
        assert!((r[0].0 - 1.12).abs() < 0.05, "{r:?}");
        assert!((r[0].1 - 1.88).abs() < 0.05, "{r:?}");
    }
}
