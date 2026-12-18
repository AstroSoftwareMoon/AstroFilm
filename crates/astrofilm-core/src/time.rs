//! Tiempo: segundos en coma flotante en el modelo, fotogramas exactos al pintar.

/// Redondea `t` al fotograma más cercano para `fps`.
pub fn snap_to_frame(t: f64, fps: f64) -> f64 {
    if fps <= 0.0 {
        return t;
    }
    (t * fps).round() / fps
}

/// Índice de fotograma (hacia abajo) de `t`.
pub fn frame_index(t: f64, fps: f64) -> i64 {
    (t * fps + 1e-6).floor() as i64
}

/// Formato `HH:MM:SS:FF`.
pub fn timecode(t: f64, fps: f64) -> String {
    let fps_i = fps.round().max(1.0) as i64;
    let total = frame_index(t.max(0.0), fps);
    let ff = total % fps_i;
    let s = total / fps_i;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        s / 3600,
        (s / 60) % 60,
        s % 60,
        ff
    )
}

/// Formato corto `M:SS.d` para etiquetas.
pub fn short(t: f64) -> String {
    let t = t.max(0.0);
    let m = (t / 60.0).floor() as i64;
    let s = t - m as f64 * 60.0;
    format!("{m}:{s:04.1}")
}

/// Convierte decibelios a ganancia lineal.
pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Convierte ganancia lineal a decibelios.
pub fn gain_to_db(g: f32) -> f32 {
    20.0 * g.max(1e-9).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_formats() {
        assert_eq!(timecode(0.0, 30.0), "00:00:00:00");
        assert_eq!(timecode(61.5, 30.0), "00:01:01:15");
        assert_eq!(timecode(3600.0 + 1.0 / 24.0, 24.0), "01:00:00:01");
    }

    #[test]
    fn snapping() {
        assert!((snap_to_frame(1.02, 30.0) - 1.0333333).abs() < 1e-4);
        assert!((db_to_gain(-6.0) - 0.501).abs() < 1e-3);
        assert!((gain_to_db(1.0)).abs() < 1e-6);
    }
}
