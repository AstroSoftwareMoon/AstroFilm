//! Parámetros animables con fotogramas clave y curvas de suavizado.

use serde::{Deserialize, Serialize};

/// Curva entre dos fotogramas clave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    /// Salto sin interpolar.
    Hold,
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    /// Rebote suave al final (estilo "muelle").
    Spring,
}

impl Easing {
    pub fn apply(self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Easing::Hold => 0.0,
            Easing::Linear => x,
            Easing::EaseIn => x * x * x,
            Easing::EaseOut => 1.0 - (1.0 - x).powi(3),
            Easing::EaseInOut => {
                if x < 0.5 {
                    4.0 * x * x * x
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
                }
            }
            Easing::Spring => {
                let c4 = (2.0 * std::f32::consts::PI) / 3.0;
                if x == 0.0 || x == 1.0 {
                    x
                } else {
                    2f32.powf(-10.0 * x) * ((x * 10.0 - 0.75) * c4).sin() + 1.0
                }
            }
        }
    }

    pub const ALL: [Easing; 6] = [
        Easing::Hold,
        Easing::Linear,
        Easing::EaseIn,
        Easing::EaseOut,
        Easing::EaseInOut,
        Easing::Spring,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Easing::Hold => "Mantener",
            Easing::Linear => "Lineal",
            Easing::EaseIn => "Entrada suave",
            Easing::EaseOut => "Salida suave",
            Easing::EaseInOut => "Suave",
            Easing::Spring => "Muelle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    /// Tiempo local del clip, en segundos.
    pub t: f64,
    pub value: f32,
    #[serde(default)]
    pub easing: Easing,
}

/// Un número que puede animarse. Sin fotogramas clave vale `value`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub value: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Keyframe>,
}

impl Param {
    pub const fn new(value: f32) -> Self {
        Self {
            value,
            keys: Vec::new(),
        }
    }

    pub fn is_animated(&self) -> bool {
        !self.keys.is_empty()
    }

    /// Valor en el tiempo local `t`.
    pub fn at(&self, t: f64) -> f32 {
        let k = &self.keys;
        match k.len() {
            0 => self.value,
            1 => k[0].value,
            _ => {
                if t <= k[0].t {
                    return k[0].value;
                }
                if t >= k[k.len() - 1].t {
                    return k[k.len() - 1].value;
                }
                let i = k.partition_point(|kf| kf.t <= t);
                let (a, b) = (k[i - 1], k[i]);
                let span = (b.t - a.t).max(1e-9);
                let x = ((t - a.t) / span) as f32;
                a.value + (b.value - a.value) * a.easing.apply(x)
            }
        }
    }

    /// Inserta o sustituye el fotograma clave en `t` (mantiene el orden).
    pub fn set_key(&mut self, t: f64, value: f32, easing: Easing) {
        if let Some(k) = self.keys.iter_mut().find(|k| (k.t - t).abs() < 1e-4) {
            k.value = value;
            k.easing = easing;
        } else {
            self.keys.push(Keyframe { t, value, easing });
            self.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
        }
    }

    pub fn remove_key_near(&mut self, t: f64, tol: f64) -> bool {
        let before = self.keys.len();
        self.keys.retain(|k| (k.t - t).abs() > tol);
        before != self.keys.len()
    }

    /// Desplaza todos los fotogramas clave (al recortar el inicio de un clip).
    pub fn shift(&mut self, dt: f64) {
        for k in &mut self.keys {
            k.t += dt;
        }
    }

    /// Deja solo los fotogramas clave dentro de `[from, to)` y los mueve a `from`=0.
    pub fn slice(&self, from: f64, to: f64) -> Param {
        let mut p = Param::new(self.at(from));
        if self.is_animated() {
            p.keys.push(Keyframe {
                t: 0.0,
                value: self.at(from),
                easing: Easing::Linear,
            });
            for k in &self.keys {
                if k.t > from && k.t < to {
                    p.keys.push(Keyframe {
                        t: k.t - from,
                        ..*k
                    });
                }
            }
            p.keys.push(Keyframe {
                t: to - from,
                value: self.at(to),
                easing: Easing::Linear,
            });
        }
        p
    }
}

impl From<f32> for Param {
    fn from(v: f32) -> Self {
        Param::new(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates() {
        let mut p = Param::new(0.0);
        p.set_key(0.0, 0.0, Easing::Linear);
        p.set_key(2.0, 10.0, Easing::Linear);
        assert_eq!(p.at(-1.0), 0.0);
        assert!((p.at(1.0) - 5.0).abs() < 1e-5);
        assert_eq!(p.at(5.0), 10.0);
    }

    #[test]
    fn easing_endpoints() {
        for e in Easing::ALL {
            if e != Easing::Hold {
                assert!((e.apply(1.0) - 1.0).abs() < 1e-4, "{e:?}");
            }
            assert!(e.apply(0.0).abs() < 1e-4, "{e:?}");
        }
    }

    #[test]
    fn slicing_keeps_shape() {
        let mut p = Param::new(0.0);
        p.set_key(0.0, 0.0, Easing::Linear);
        p.set_key(4.0, 4.0, Easing::Linear);
        let s = p.slice(1.0, 3.0);
        assert!((s.at(0.0) - 1.0).abs() < 1e-5);
        assert!((s.at(2.0) - 3.0).abs() < 1e-5);
    }
}
