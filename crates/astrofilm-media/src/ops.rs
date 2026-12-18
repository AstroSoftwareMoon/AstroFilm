//! Operaciones "inteligentes" sobre el proyecto que necesitan leer medios:
//! quitar silencios, cortar al ritmo, reencuadrar, detectar escenas, igualar
//! color, normalizar sonoridad y ducking. Todo local.

use crate::decode::{self, AudioCache};
use anyhow::{Context, Result, anyhow};
use astrofilm_analysis::{beats, color, loudness, saliency, scenes, silence};
use astrofilm_core::*;
use astrofilm_render::AudioSource;

/// Une tramos solapados o muy próximos.
pub fn merge_ranges(mut r: Vec<(f64, f64)>, gap: f64) -> Vec<(f64, f64)> {
    r.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in r {
        match out.last_mut() {
            Some(l) if a <= l.1 + gap => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// Pista cuyo audio manda (la de diálogo): V1 si sus clips tienen sonido, si no A1.
pub fn dialogue_track(p: &Project) -> Option<Id> {
    let v1 = p.main_track(TrackKind::Video);
    if let Some(v) = v1.and_then(|id| p.track(id))
        && v.clips.iter().any(|c| {
            c.asset()
                .and_then(|a| p.asset(a))
                .is_some_and(|a| a.has_audio)
        })
    {
        return Some(v.id);
    }
    p.tracks
        .iter()
        .find(|t| t.kind == TrackKind::Audio && !t.clips.is_empty())
        .map(|t| t.id)
}

/// Tramos silenciosos (tiempo de la línea de tiempo) de una pista.
pub fn find_silences(
    p: &Project,
    audio: &AudioCache,
    track: Id,
    o: silence::SilenceOptions,
) -> Vec<(f64, f64)> {
    let Some(tr) = p.track(track) else {
        return vec![];
    };
    let mut ranges = Vec::new();
    for c in &tr.clips {
        let Some(a) = c.asset().and_then(|id| p.asset(id)) else {
            continue;
        };
        let Some(pcm) = audio.pcm(a) else { continue };
        let mono = pcm.mono();
        let s0 = (c.in_point * pcm.rate as f64) as usize;
        let s1 = ((c.out_point() * pcm.rate as f64) as usize).min(mono.len());
        if s1 <= s0 {
            continue;
        }
        let found = silence::detect(&mono[s0..s1], pcm.rate, o);
        // Un plano casi todo "silencio" es un plano de recurso, no diálogo: se respeta.
        let silent: f64 = found.iter().map(|(a, b)| b - a).sum();
        if silent > 0.85 * (s1 - s0) as f64 / pcm.rate as f64 {
            continue;
        }
        for (a0, b0) in found {
            let (ta, tb) = (
                c.timeline_time(c.in_point + a0 * c.speed),
                c.timeline_time(c.in_point + b0 * c.speed),
            );
            let (ta, tb) = (ta.min(tb).max(c.start), ta.max(tb).min(c.end()));
            if tb - ta > 0.05 {
                ranges.push((ta, tb));
            }
        }
    }
    merge_ranges(ranges, 0.02)
}

/// Quita los silencios de la pista de diálogo en todas las pistas (ripple).
/// Devuelve (tramos quitados, segundos ahorrados).
pub fn remove_silences(
    p: &mut Project,
    audio: &AudioCache,
    o: silence::SilenceOptions,
) -> Result<(usize, f64)> {
    let track = dialogue_track(p).ok_or_else(|| anyhow!("no hay ninguna pista con voz"))?;
    let ranges = find_silences(p, audio, track, o);
    let saved: f64 = ranges.iter().map(|(a, b)| b - a).sum();
    let music = p.music_tracks();
    let tracks: Vec<Id> = p
        .tracks
        .iter()
        .map(|t| t.id)
        .filter(|t| *t == track || !music.contains(t))
        .collect();
    let n = p.delete_ranges_on(&tracks, &ranges, true)?;
    Ok((n, saved))
}

/// Analiza el ritmo de un medio y lo guarda en él.
pub fn analyze_beats(p: &mut Project, audio: &AudioCache, asset: Id) -> Result<(f32, usize)> {
    let a = p
        .asset(asset)
        .ok_or_else(|| anyhow!("no existe el medio {asset}"))?
        .clone();
    let pcm = audio
        .pcm(&a)
        .ok_or_else(|| anyhow!("«{}» no tiene audio", a.name))?;
    let r = beats::detect(&pcm.mono(), pcm.rate, 70.0, 180.0);
    let am = p.asset_mut(asset).unwrap();
    am.beats = r.beats.clone();
    am.bpm = Some(r.bpm);
    Ok((r.bpm, r.beats.len()))
}

/// Clip de música (el primero de una pista de audio con medio de audio).
pub fn music_clip(p: &Project) -> Option<Clip> {
    p.tracks
        .iter()
        .filter(|t| t.kind == TrackKind::Audio && !t.muted)
        .rev()
        .flat_map(|t| t.clips.iter())
        .find(|c| {
            c.asset()
                .and_then(|a| p.asset(a))
                .is_some_and(|a| a.kind == MediaKind::Audio)
        })
        .cloned()
}

/// Pulsos de la música en tiempo de la línea de tiempo.
pub fn timeline_beats(p: &Project) -> Vec<f64> {
    let Some(c) = music_clip(p) else {
        return vec![];
    };
    let Some(a) = c.asset().and_then(|id| p.asset(id)) else {
        return vec![];
    };
    let mut v: Vec<f64> = a
        .beats
        .iter()
        .filter(|b| **b >= c.in_point && **b <= c.out_point())
        .map(|b| c.timeline_time(*b))
        .collect();
    v.sort_by(f64::total_cmp);
    v
}

/// Ajusta los cortes de la pista principal a los pulsos de la música.
/// Sin `beats_per_cut`, cada plano conserva más o menos su duración y su
/// final cae en el pulso más cercano; con `Some(n)`, cada plano dura `n` pulsos.
pub fn cut_to_beat(
    p: &mut Project,
    audio: &AudioCache,
    beats_per_cut: Option<usize>,
) -> Result<usize> {
    let music =
        music_clip(p).ok_or_else(|| anyhow!("pon una canción en una pista de audio primero"))?;
    let asset = music.asset().unwrap();
    if p.asset(asset).is_some_and(|a| a.beats.is_empty()) {
        analyze_beats(p, audio, asset)?;
    }
    let grid = timeline_beats(p);
    if grid.len() < 2 {
        return Err(anyhow!("no se encontraron pulsos en la música"));
    }
    let v1 = p
        .main_track(TrackKind::Video)
        .ok_or_else(|| anyhow!("no hay pista de vídeo"))?;
    let ids: Vec<Id> = p.track(v1).unwrap().clips.iter().map(|c| c.id).collect();
    if ids.is_empty() {
        return Err(anyhow!("la pista de vídeo está vacía"));
    }
    let mut cursor = p.track(v1).unwrap().clips[0].start;
    let mut changed = 0;
    for (i, &id) in ids.iter().enumerate() {
        let c = p.clip(id).unwrap().1.clone();
        let avail = p.source_available(&c);
        let candidates: Vec<f64> = grid
            .iter()
            .copied()
            .filter(|b| *b > cursor + 0.2 && *b - cursor <= avail + 1e-6)
            .collect();
        let end = match beats_per_cut {
            Some(n) => {
                let first = grid
                    .iter()
                    .position(|b| *b > cursor + 0.05)
                    .unwrap_or(grid.len() - 1);
                let k = (first + n.max(1) - 1).min(grid.len() - 1);
                candidates
                    .iter()
                    .copied()
                    .filter(|b| *b <= grid[k] + 1e-6)
                    .next_back()
            }
            None => {
                let target = cursor + c.duration;
                candidates
                    .iter()
                    .copied()
                    .min_by(|a, b| (a - target).abs().total_cmp(&(b - target).abs()))
            }
        };
        let end = end.unwrap_or(cursor + c.duration.min(avail));
        let cm = p.clip_mut(id).unwrap();
        cm.start = cursor;
        cm.duration = (end - cursor).max(edit::MIN_DURATION);
        cm.transition_in = None;
        cursor = end;
        changed += 1;
        if end >= *grid.last().unwrap() - 1e-6 {
            // Se acabó la música: lo que quede se queda fuera.
            for r in &ids[i + 1..] {
                p.delete_clip(*r, false)?;
            }
            break;
        }
    }
    p.track_mut(v1).unwrap().sort();
    // Marcadores de pulso (los de compás) para verlos en la línea de tiempo.
    p.markers.retain(|m| m.kind != MarkerKind::Beat);
    for (i, b) in grid.iter().enumerate().filter(|(i, _)| i % 4 == 0) {
        let id = p.alloc_id();
        p.markers.push(Marker {
            id,
            time: *b,
            label: format!("♪ {}", i / 4 + 1),
            kind: MarkerKind::Beat,
        });
    }
    p.markers.sort_by(|a, b| a.time.total_cmp(&b.time));
    Ok(changed)
}

/// Calcula la trayectoria de interés de un medio de vídeo.
pub fn analyze_saliency(p: &mut Project, asset: Id) -> Result<usize> {
    let a = p
        .asset(asset)
        .ok_or_else(|| anyhow!("no existe el medio {asset}"))?
        .clone();
    if a.kind != MediaKind::Video {
        return Ok(0);
    }
    let step = 0.25;
    let frames = decode::sample_frames(&a.path, step, 64, 36, true)?;
    let tr = saliency::track(&frames, 64, 36, step);
    let n = tr.len();
    p.asset_mut(asset).unwrap().saliency = tr;
    Ok(n)
}

/// Reencuadre automático: analiza todos los vídeos usados.
pub fn auto_reframe(p: &mut Project) -> Result<usize> {
    let used: Vec<Id> = p
        .media
        .iter()
        .filter(|m| m.kind == MediaKind::Video && m.saliency.is_empty())
        .map(|m| m.id)
        .collect();
    let mut n = 0;
    for id in used {
        if p.all_clips().any(|(_, c)| c.asset() == Some(id)) {
            analyze_saliency(p, id)?;
            n += 1;
        }
    }
    Ok(n)
}

/// Detecta cambios de plano dentro de un clip y lo corta en ellos.
pub fn split_scenes(p: &mut Project, clip: Id) -> Result<usize> {
    let (_, c) = p
        .clip(clip)
        .ok_or_else(|| anyhow!("no existe el clip {clip}"))?;
    let c = c.clone();
    let a = c
        .asset()
        .and_then(|id| p.asset(id))
        .ok_or_else(|| anyhow!("el clip no es un vídeo"))?
        .clone();
    if a.kind != MediaKind::Video {
        return Ok(0);
    }
    let step = 0.2;
    let frames = decode::sample_frames(&a.path, step, 48, 27, false)?;
    let cuts = scenes::detect(&frames, step, 0.18);
    let mut times: Vec<f64> = cuts
        .into_iter()
        .filter(|s| *s > c.in_point + 0.2 && *s < c.out_point() - 0.2)
        .map(|s| c.timeline_time(s))
        .collect();
    times.sort_by(|x, y| y.total_cmp(x));
    let mut n = 0;
    for t in times {
        // Siempre cortamos el trozo que contiene t (los ids cambian al cortar).
        let tr = p.track_of_clip(clip).unwrap();
        if let Some(target) = p.track(tr).and_then(|tr| tr.clip_at(t)).map(|c| c.id)
            && p.split_clip(target, t)?.is_some()
        {
            n += 1;
        }
    }
    Ok(n)
}

fn middle_rgb(p: &Project, clip: &Clip) -> Result<Vec<u8>> {
    let a = clip
        .asset()
        .and_then(|id| p.asset(id))
        .ok_or_else(|| anyhow!("el clip «{}» no es un vídeo", clip.name))?;
    let t = clip.source_time(clip.start + clip.duration / 2.0);
    let f = decode::decode_frame(&a.path, t, 160, 90)?;
    Ok(f.to_rgb8_over([0.0; 3]))
}

/// Iguala el color de `target` al de `reference`.
pub fn match_color(p: &mut Project, target: Id, reference: Id) -> Result<()> {
    let t = p
        .clip(target)
        .ok_or_else(|| anyhow!("no existe el clip {target}"))?
        .1
        .clone();
    let r = p
        .clip(reference)
        .ok_or_else(|| anyhow!("no existe el clip {reference}"))?
        .1
        .clone();
    let st = color::stats(&middle_rgb(p, &t)?);
    let sr = color::stats(&middle_rgb(p, &r)?);
    let (gain, offset) = color::match_stats(st, sr, 0.85);
    let c = p.clip_mut(target).unwrap();
    c.effects
        .retain(|e| !matches!(e, Effect::ColorMatch { .. }));
    c.effects.push(Effect::ColorMatch { gain, offset });
    Ok(())
}

/// Ajusta la ganancia general para llegar a `target` LUFS (−14 para YouTube/Spotify).
pub fn normalize_loudness(p: &mut Project, audio: &AudioCache, target: f64) -> Result<(f64, f64)> {
    let rate = 24_000;
    let dur = p.duration();
    if dur <= 0.0 {
        return Err(anyhow!("el proyecto está vacío"));
    }
    let mut flat = p.clone();
    flat.settings.master_gain_db = 0.0;
    let src = Resampled { inner: audio, rate };
    let mix = astrofilm_render::mix(&flat, 0.0, (dur * rate as f64) as usize, rate, &src);
    let before =
        loudness::integrated_lufs(&mix, rate).context("no hay sonido suficiente para medir")?;
    let gain = loudness::normalization_gain(&mix, rate, target, -1.0).unwrap_or(0.0);
    p.settings.master_gain_db = gain as f32;
    Ok((before, gain))
}

/// Adaptador: el mezclador remuestrea solo, así que basta con la caché original.
struct Resampled<'a> {
    inner: &'a AudioCache,
    #[allow(dead_code)]
    rate: u32,
}
impl AudioSource for Resampled<'_> {
    fn pcm(&self, a: &MediaAsset) -> Option<std::sync::Arc<astrofilm_render::Pcm>> {
        self.inner.pcm(a)
    }
}

/// Baja la música cuando hay voz (ducking) con fotogramas clave suaves.
pub fn auto_duck(p: &mut Project, audio: &AudioCache, duck_db: f32) -> Result<usize> {
    let voice = dialogue_track(p).ok_or_else(|| anyhow!("no hay pista de voz"))?;
    let music = music_clip(p).ok_or_else(|| anyhow!("no hay música"))?;
    let music_track = p.track_of_clip(music.id).unwrap();
    if music_track == voice {
        return Err(anyhow!("la voz y la música están en la misma pista"));
    }
    // Mezcla solo la voz.
    let mut solo = p.clone();
    for t in &mut solo.tracks {
        t.muted = t.id != voice;
    }
    solo.settings.master_gain_db = 0.0;
    let rate = 8000;
    let dur = p.duration();
    let mix = astrofilm_render::mix(&solo, 0.0, (dur * rate as f64) as usize, rate, audio);
    let mono: Vec<f32> = mix.chunks_exact(2).map(|c| (c[0] + c[1]) * 0.5).collect();
    let win = 0.1;
    let act = loudness::activity(&mono, rate, win, -35.0);
    // Cerrar huecos cortos (respiraciones).
    let mut talk: Vec<(f64, f64)> = Vec::new();
    for (i, a) in act.iter().enumerate() {
        if *a > 0.5 {
            let t = i as f64 * win;
            match talk.last_mut() {
                Some(l) if t - l.1 < 0.6 => l.1 = t + win,
                _ => talk.push((t, t + win)),
            }
        }
    }
    let mut keys = 0;
    let ids: Vec<Id> = p
        .track(music_track)
        .unwrap()
        .clips
        .iter()
        .map(|c| c.id)
        .collect();
    for id in ids {
        let c = p.clip_mut(id).unwrap();
        let base = c.volume_db.value;
        c.volume_db.keys.clear();
        for (a, b) in &talk {
            let (la, lb) = (a - c.start, b - c.start);
            if lb < 0.0 || la > c.duration {
                continue;
            }
            c.volume_db
                .set_key((la - 0.35).max(0.0), base, Easing::EaseInOut);
            c.volume_db
                .set_key(la.max(0.0), base + duck_db, Easing::Linear);
            c.volume_db
                .set_key(lb.min(c.duration), base + duck_db, Easing::EaseInOut);
            c.volume_db
                .set_key((lb + 0.6).min(c.duration), base, Easing::Linear);
            keys += 4;
        }
    }
    Ok(keys)
}

/// Tira de miniaturas: `count` fotogramas RGBA8 de alto `h` repartidos por el medio.
pub fn filmstrip(a: &MediaAsset, count: usize, h: u32) -> Result<(u32, u32, Vec<Vec<u8>>)> {
    let (w, hh) = decode::fit_size(a.width, a.height, h * 4, h);
    if a.kind == MediaKind::Image {
        let f = decode::decode_frame(&a.path, 0.0, w, hh)?;
        return Ok((w, hh, vec![f.to_rgba8()]));
    }
    let every = (a.duration / count.max(1) as f64).max(0.05);
    let out = crate::ffmpeg::cmd()
        .arg("-i")
        .arg(&a.path)
        .args(["-an", "-vf"])
        .arg(format!("fps=1/{every:.4},scale={w}:{hh},format=rgba"))
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stderr(std::process::Stdio::null())
        .output()?;
    let n = (w * hh * 4) as usize;
    Ok((
        w,
        hh,
        out.stdout
            .chunks_exact(n)
            .take(count)
            .map(|c| c.to_vec())
            .collect(),
    ))
}

/// Picos de forma de onda de un medio.
pub fn waveform(a: &MediaAsset, audio: &AudioCache, per_second: usize) -> Vec<f32> {
    let Some(pcm) = audio.pcm(a) else {
        return vec![];
    };
    let buckets = (pcm.duration() * per_second as f64).ceil() as usize;
    astrofilm_analysis::waveform::peaks(&pcm.mono(), buckets.max(1))
}

#[cfg(test)]
mod tests {
    #[test]
    fn merges() {
        let m = super::merge_ranges(vec![(5.0, 6.0), (0.0, 1.0), (0.9, 2.0)], 0.0);
        assert_eq!(m, vec![(0.0, 2.0), (5.0, 6.0)]);
    }
}
