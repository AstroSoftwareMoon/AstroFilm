//! Mezclador de audio: clips, volumen con fotogramas clave, fundidos,
//! velocidad, inverso, pistas silenciadas/solo y ganancia general.

use astrofilm_core::time::db_to_gain;
use astrofilm_core::*;
use std::sync::Arc;

/// Audio decodificado de un medio: estéreo entrelazado a `rate` Hz.
#[derive(Debug, Clone)]
pub struct Pcm {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Pcm {
    pub fn frames(&self) -> usize {
        self.samples.len() / 2
    }
    pub fn duration(&self) -> f64 {
        self.frames() as f64 / self.rate as f64
    }
    /// Mono (media de canales), útil para análisis.
    pub fn mono(&self) -> Vec<f32> {
        self.samples
            .chunks_exact(2)
            .map(|c| (c[0] + c[1]) * 0.5)
            .collect()
    }
    #[inline]
    fn at(&self, t: f64) -> (f32, f32) {
        let pos = t * self.rate as f64;
        let i = pos.floor();
        if i < 0.0 {
            return (0.0, 0.0);
        }
        let i = i as usize;
        let n = self.frames();
        if i + 1 >= n {
            return (0.0, 0.0);
        }
        let f = (pos - i as f64) as f32;
        let l = self.samples[i * 2] + (self.samples[i * 2 + 2] - self.samples[i * 2]) * f;
        let r = self.samples[i * 2 + 1] + (self.samples[i * 2 + 3] - self.samples[i * 2 + 1]) * f;
        (l, r)
    }
}

pub trait AudioSource: Sync {
    fn pcm(&self, asset: &MediaAsset) -> Option<Arc<Pcm>>;
}

pub struct NoAudio;
impl AudioSource for NoAudio {
    fn pcm(&self, _: &MediaAsset) -> Option<Arc<Pcm>> {
        None
    }
}

/// Mezcla `[t0, t0 + frames/rate)` en estéreo entrelazado.
pub fn mix(p: &Project, t0: f64, frames: usize, rate: u32, src: &dyn AudioSource) -> Vec<f32> {
    let mut out = vec![0f32; frames * 2];
    let t1 = t0 + frames as f64 / rate as f64;
    let master = db_to_gain(p.settings.master_gain_db);
    for track in &p.tracks {
        if track.muted || track.kind == TrackKind::Text {
            continue;
        }
        let tg = db_to_gain(track.volume_db);
        for c in track
            .clips
            .iter()
            .filter(|c| c.end() > t0 && c.start < t1 && !c.mute_audio)
        {
            let Some(a) = c.asset().and_then(|id| p.asset(id)) else {
                continue;
            };
            if !a.has_audio && a.kind != MediaKind::Audio {
                continue;
            }
            let Some(pcm) = src.pcm(a) else { continue };
            let i0 = (((c.start - t0) * rate as f64).floor().max(0.0)) as usize;
            let i1 = ((((c.end() - t0) * rate as f64).ceil()) as usize).min(frames);
            let animated = c.volume_db.is_animated();
            let static_g = db_to_gain(c.volume_db.value);
            for i in i0..i1 {
                let t = t0 + i as f64 / rate as f64;
                if !c.contains(t) {
                    continue;
                }
                let local = t - c.start;
                let st = c.source_time(t);
                let (l, r) = pcm.at(st);
                let g = if animated {
                    db_to_gain(c.volume_db.at(local))
                } else {
                    static_g
                };
                let g = g * c.fade_factor(t) * tg * master;
                out[i * 2] += l * g;
                out[i * 2 + 1] += r * g;
            }
        }
    }
    // Limitador suave para evitar recortes.
    for s in &mut out {
        if s.abs() > 0.95 {
            *s = s.signum() * (0.95 + (s.abs() - 0.95).tanh() * 0.05);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tone;
    impl AudioSource for Tone {
        fn pcm(&self, _: &MediaAsset) -> Option<Arc<Pcm>> {
            Some(Arc::new(Pcm {
                rate: 1000,
                samples: vec![0.5; 2000 * 2],
            }))
        }
    }

    #[test]
    fn mixes_with_gain_and_mute() {
        let mut p = Project::new("t");
        let a = p.add_asset(MediaAsset {
            id: 0,
            name: "m".into(),
            path: "m".into(),
            kind: MediaKind::Audio,
            duration: 2.0,
            width: 0,
            height: 0,
            fps: 0.0,
            has_audio: true,
            proxy: None,
            beats: vec![],
            bpm: None,
            saliency: vec![],
            words: vec![],
        });
        let c = p.append_asset(a, None).unwrap();
        let buf = mix(&p, 0.0, 1000, 1000, &Tone);
        assert!((buf[1000] - 0.5).abs() < 1e-4);
        p.clip_mut(c).unwrap().volume_db = astrofilm_core::Param::new(-6.0206);
        let buf = mix(&p, 0.0, 1000, 1000, &Tone);
        assert!((buf[1000] - 0.25).abs() < 1e-3);
        let t = p.track_of_clip(c).unwrap();
        p.track_mut(t).unwrap().muted = true;
        assert!(mix(&p, 0.0, 100, 1000, &Tone).iter().all(|s| *s == 0.0));
    }
}
