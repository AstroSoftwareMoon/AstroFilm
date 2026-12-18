//! Detección de pulsos: flujo espectral + tempo por autocorrelación +
//! rejilla de pulsos alineada con los ataques. Sirve para cortar al ritmo.

use rustfft::{FftPlanner, num_complex::Complex};

#[derive(Debug, Clone)]
pub struct BeatResult {
    pub bpm: f32,
    pub beats: Vec<f64>,
    /// Fuerza de ataque por ventana (para pintar).
    pub onset: Vec<f32>,
    pub hop_seconds: f64,
}

/// Curva de ataques (flujo espectral con compresión logarítmica).
pub fn onset_envelope(mono: &[f32], rate: u32) -> (Vec<f32>, f64) {
    let n = 1024;
    let hop = 512;
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let window: Vec<f32> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect();
    let mut prev = vec![0f32; n / 2];
    let mut env = Vec::new();
    let mut buf = vec![Complex::new(0.0, 0.0); n];
    let mut i = 0;
    while i + n <= mono.len() {
        for k in 0..n {
            buf[k] = Complex::new(mono[i + k] * window[k], 0.0);
        }
        fft.process(&mut buf);
        let mut flux = 0.0;
        for k in 1..n / 2 {
            let mag = (1.0 + 100.0 * buf[k].norm()).ln();
            let d = mag - prev[k];
            if d > 0.0 {
                flux += d;
            }
            prev[k] = mag;
        }
        env.push(flux);
        i += hop;
    }
    // Quitar la tendencia (media móvil) y normalizar.
    let w = 8;
    let mean: Vec<f32> = (0..env.len())
        .map(|j| {
            let a = j.saturating_sub(w);
            let b = (j + w + 1).min(env.len());
            env[a..b].iter().sum::<f32>() / (b - a) as f32
        })
        .collect();
    let mut out: Vec<f32> = env
        .iter()
        .zip(&mean)
        .map(|(e, m)| (e - m).max(0.0))
        .collect();
    let mx = out.iter().copied().fold(0.0, f32::max).max(1e-9);
    for v in &mut out {
        *v /= mx;
    }
    (out, hop as f64 / rate as f64)
}

/// Detecta tempo y pulsos. `min_bpm..max_bpm` acota la búsqueda.
pub fn detect(mono: &[f32], rate: u32, min_bpm: f32, max_bpm: f32) -> BeatResult {
    let (env, hop_s) = onset_envelope(mono, rate);
    if env.len() < 16 {
        return BeatResult {
            bpm: 0.0,
            beats: vec![],
            onset: env,
            hop_seconds: hop_s,
        };
    }
    // Envolvente suavizada: tolera que el periodo no caiga en una ventana exacta.
    let sm: Vec<f32> = (0..env.len())
        .map(|j| {
            let mut acc = 0.0;
            let mut wsum = 0.0;
            for d in -2i32..=2 {
                let k = j as i32 + d;
                if k >= 0 && (k as usize) < env.len() {
                    let w = [0.25, 0.6, 1.0, 0.6, 0.25][(d + 2) as usize];
                    acc += env[k as usize] * w;
                    wsum += w;
                }
            }
            acc / wsum
        })
        .collect();
    let lag_min = ((60.0 / max_bpm) as f64 / hop_s).floor().max(1.0) as usize;
    let lag_max = (((60.0 / min_bpm) as f64 / hop_s).ceil() as usize).min(sm.len() / 2);
    let ac = |lag: usize| -> f32 {
        if lag == 0 || lag >= sm.len() {
            return 0.0;
        }
        let mut s = 0.0;
        for i in lag..sm.len() {
            s += sm[i] * sm[i - lag];
        }
        s / (sm.len() - lag) as f32
    };
    let scores: Vec<(usize, f32)> = (lag_min..=lag_max.max(lag_min))
        .map(|lag| {
            let bpm = 60.0 / (lag as f64 * hop_s);
            let wgt = (-0.5 * ((bpm / 120.0).log2()).powi(2)).exp() as f32;
            (lag, ac(lag) * (0.6 + 0.4 * wgt))
        })
        .collect();
    let mut best = scores
        .iter()
        .copied()
        .fold((lag_min, f32::MIN), |b, x| if x.1 > b.1 { x } else { b });
    // Evitar errores de octava: si la mitad del periodo también es fuerte, quedarse con ella.
    let half = best.0 as f64 / 2.0;
    if half >= lag_min as f64 {
        let h = scores
            .iter()
            .filter(|(l, _)| (*l as f64 - half).abs() <= 1.0)
            .fold((0usize, f32::MIN), |b, x| if x.1 > b.1 { *x } else { b });
        if h.1 > best.1 * 0.6 {
            best = h;
        }
    }
    // Afinar con interpolación parabólica.
    let (l0, l1, l2) = (ac(best.0 - 1), ac(best.0), ac(best.0 + 1));
    let denom = l0 - 2.0 * l1 + l2;
    let frac = if denom.abs() > 1e-9 {
        (0.5 * (l0 - l2) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let period = best.0 as f64 + frac as f64;
    let bpm = (60.0 / (period * hop_s)) as f32;
    // Fase: la que más energía de ataque acumula.
    let p = period.round().max(1.0) as usize;
    let mut best_phase = (0usize, f32::MIN);
    for ph in 0..p {
        let s: f32 = (ph..env.len()).step_by(p).map(|i| env[i]).sum();
        if s > best_phase.1 {
            best_phase = (ph, s);
        }
    }
    // Rejilla con ajuste local a ±2 ventanas del ataque más fuerte.
    let mut beats = Vec::new();
    let mut pos = best_phase.0 as f64;
    while (pos as usize) < env.len() {
        let c = pos.round() as usize;
        let a = c.saturating_sub(2);
        let b = (c + 3).min(env.len());
        let local = (a..b)
            .max_by(|x, y| env[*x].total_cmp(&env[*y]))
            .unwrap_or(c);
        let t = local as f64 * hop_s + 512.0 / rate as f64;
        beats.push(t);
        pos = local as f64 + period;
    }
    BeatResult {
        bpm,
        beats,
        onset: env,
        hop_seconds: hop_s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_click_track_tempo() {
        let rate = 22050;
        let bpm = 120.0;
        let secs = 12.0;
        let mut s = vec![0f32; (rate as f32 * secs) as usize];
        let period = (60.0 / bpm * rate as f32) as usize;
        let mut i = period / 4;
        while i < s.len() {
            for k in 0..400.min(s.len() - i) {
                let env = (-(k as f32) / 80.0).exp();
                s[i + k] += env * ((k as f32 * 0.9).sin() + (k as f32 * 0.31).sin()) * 0.6;
            }
            i += period;
        }
        let r = detect(&s, rate, 60.0, 200.0);
        assert!((r.bpm - 120.0).abs() < 4.0, "bpm {}", r.bpm);
        assert!(r.beats.len() >= 20, "{}", r.beats.len());
        // Separación media ≈ 0.5 s.
        let d: f64 =
            r.beats.windows(2).map(|w| w[1] - w[0]).sum::<f64>() / (r.beats.len() - 1) as f64;
        assert!((d - 0.5).abs() < 0.03, "{d}");
    }
}
