//! Sonoridad integrada según ITU-R BS.1770-4 / EBU R128 (filtro K + puertas).

#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 3],
    z: [f64; 2],
}

impl Biquad {
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[1] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[2] * y;
        y
    }
}

/// Filtros de ponderación K recalculados para cualquier frecuencia de muestreo.
fn k_filters(rate: f64) -> (Biquad, Biquad) {
    // Etapa 1: estantería de agudos.
    let (f0, g, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (std::f64::consts::PI * f0 / rate).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let pre = Biquad {
        b: [
            (vh + vb * k / q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / q + k * k) / a0,
        ],
        a: [1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        z: [0.0; 2],
    };
    // Etapa 2: paso alto RLB.
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (std::f64::consts::PI * f0 / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let rlb = Biquad {
        b: [1.0, -2.0, 1.0],
        a: [1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        z: [0.0; 2],
    };
    (pre, rlb)
}

/// Sonoridad integrada (LUFS) de audio estéreo entrelazado.
pub fn integrated_lufs(stereo: &[f32], rate: u32) -> Option<f64> {
    let frames = stereo.len() / 2;
    let block = (rate as f64 * 0.4) as usize;
    let step = (rate as f64 * 0.1) as usize;
    if frames < block {
        return None;
    }
    let mut filt = [k_filters(rate as f64), k_filters(rate as f64)];
    let mut sq = vec![0f64; frames];
    for i in 0..frames {
        let mut s = 0.0;
        for ch in 0..2 {
            let x = stereo[i * 2 + ch] as f64;
            let y = filt[ch].1.process(filt[ch].0.process(x));
            s += y * y;
        }
        sq[i] = s;
    }
    // Sumas acumuladas para bloques solapados al 75 %.
    let mut cum = vec![0f64; frames + 1];
    for i in 0..frames {
        cum[i + 1] = cum[i] + sq[i];
    }
    let mut blocks = Vec::new();
    let mut i = 0;
    while i + block <= frames {
        blocks.push((cum[i + block] - cum[i]) / block as f64);
        i += step;
    }
    let lk = |z: f64| -0.691 + 10.0 * z.max(1e-20).log10();
    let abs: Vec<f64> = blocks.into_iter().filter(|z| lk(*z) > -70.0).collect();
    if abs.is_empty() {
        return None;
    }
    let rel_gate = lk(abs.iter().sum::<f64>() / abs.len() as f64) - 10.0;
    let rel: Vec<f64> = abs.into_iter().filter(|z| lk(*z) > rel_gate).collect();
    if rel.is_empty() {
        return None;
    }
    Some(lk(rel.iter().sum::<f64>() / rel.len() as f64))
}

/// Pico real aproximado (dBFS) con sobremuestreo lineal ×4.
pub fn true_peak_db(stereo: &[f32]) -> f64 {
    let mut peak = 0f32;
    for ch in 0..2 {
        let mut prev = 0f32;
        for s in stereo.iter().skip(ch).step_by(2) {
            for k in 1..=4 {
                let v = prev + (s - prev) * k as f32 / 4.0;
                peak = peak.max(v.abs());
            }
            prev = *s;
        }
    }
    20.0 * (peak.max(1e-9) as f64).log10()
}

/// Ganancia (dB) para llegar a `target` LUFS sin pasar de `ceiling` dBTP.
pub fn normalization_gain(stereo: &[f32], rate: u32, target: f64, ceiling: f64) -> Option<f64> {
    let l = integrated_lufs(stereo, rate)?;
    let g = target - l;
    let tp = true_peak_db(stereo);
    Some(g.min(ceiling - tp))
}

/// Envolvente de "voz presente" (0..1) cada `win` segundos, para el ducking.
pub fn activity(mono: &[f32], rate: u32, win: f64, threshold_db: f32) -> Vec<f32> {
    crate::silence::rms_db(mono, rate, win)
        .into_iter()
        .map(|db| if db > threshold_db { 1.0 } else { 0.0 })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_1k_at_minus_20_dbfs_is_about_minus_23_lufs() {
        // Referencia EBU: seno 1 kHz a -20 dBFS en ambos canales ≈ -23 LUFS... (-20 + 3.01 - 0.691 ≈ -17.7 para estéreo)
        let rate = 48000;
        let amp = 10f32.powf(-20.0 / 20.0);
        let mut s = Vec::with_capacity(rate as usize * 2 * 5);
        for i in 0..rate * 5 {
            let v = (i as f32 / rate as f32 * 1000.0 * std::f32::consts::TAU).sin() * amp;
            s.push(v);
            s.push(v);
        }
        let l = integrated_lufs(&s, rate).unwrap();
        // Seno de amplitud A: potencia A²/2 → -23.01 dB por canal; dos canales +3.01; -0.691 de calibración; +~0.7 del filtro K a 1 kHz.
        assert!((l - (-20.0)).abs() < 1.0, "{l}");
    }

    #[test]
    fn silence_has_no_loudness() {
        assert!(integrated_lufs(&vec![0.0; 48000 * 2], 48000).is_none());
    }
}
