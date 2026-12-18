//! Picos de forma de onda para pintar en la línea de tiempo.

/// Divide `mono` en `buckets` y devuelve el pico absoluto de cada uno.
pub fn peaks(mono: &[f32], buckets: usize) -> Vec<f32> {
    if mono.is_empty() || buckets == 0 {
        return vec![0.0; buckets];
    }
    let per = mono.len() as f64 / buckets as f64;
    (0..buckets)
        .map(|i| {
            let a = (i as f64 * per) as usize;
            let b = (((i + 1) as f64 * per) as usize).clamp(a + 1, mono.len());
            mono[a..b].iter().fold(0f32, |m, s| m.max(s.abs()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn peaks_len() {
        let p = super::peaks(&[0.1, -0.9, 0.2, 0.3], 2);
        assert_eq!(p, vec![0.9, 0.3]);
    }
}
