//! Subtítulos automáticos a partir de la transcripción palabra a palabra.

use anyhow::{Result, bail};
use astrofilm_core::subtitles::{group_words, to_srt};
use astrofilm_core::*;

pub const CAPTION_TRACK: &str = "Subtítulos";

/// Palabras de la línea de tiempo (en tiempo de línea de tiempo), en orden.
pub fn timeline_words(p: &Project) -> Vec<Word> {
    let mut out = Vec::new();
    for (t, c) in p.all_clips() {
        if t.muted || t.kind == TrackKind::Text {
            continue;
        }
        let Some(a) = c.asset().and_then(|id| p.asset(id)) else {
            continue;
        };
        for w in a
            .words
            .iter()
            .filter(|w| w.start >= c.in_point - 1e-3 && w.end <= c.out_point() + 1e-3)
        {
            let (s, e) = (c.timeline_time(w.start), c.timeline_time(w.end));
            out.push(Word {
                start: s.min(e),
                end: s.max(e),
                text: w.text.clone(),
            });
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out.dedup_by(|a, b| (a.start - b.start).abs() < 1e-3 && a.text == b.text);
    out
}

/// Crea (o rehace) la pista de subtítulos. Devuelve cuántos se crearon.
pub fn generate(p: &mut Project, max_chars: usize) -> Result<usize> {
    let words = timeline_words(p);
    if words.is_empty() {
        bail!("no hay transcripción: transcribe primero el audio (panel Copiloto → Transcribir)");
    }
    let cues = group_words(&words, max_chars.max(8), 4.0);
    let track = match p
        .tracks
        .iter()
        .find(|t| t.kind == TrackKind::Text && t.name == CAPTION_TRACK)
    {
        Some(t) => t.id,
        None => {
            let id = p.add_track(TrackKind::Text, CAPTION_TRACK);
            // Arriba del todo.
            let t = p.tracks.pop().unwrap();
            p.tracks.insert(0, t);
            id
        }
    };
    p.track_mut(track).unwrap().clips.clear();
    let mut n = 0;
    for (i, cue) in cues.iter().enumerate() {
        let end = cues
            .get(i + 1)
            .map(|nx| nx.start.min(cue.end + 0.4))
            .unwrap_or(cue.end + 0.4);
        let local: Vec<Word> = cue
            .words
            .iter()
            .map(|w| Word {
                start: w.start - cue.start,
                end: w.end - cue.start,
                text: w.text.clone(),
            })
            .collect();
        let id = p.alloc_id();
        let mut clip = Clip::new(
            id,
            cue.text.chars().take(24).collect::<String>(),
            ClipSource::Text {
                text: cue.text.clone(),
                style: TextStyle::subtitle(),
                words: local,
            },
            cue.start,
            0.0,
            (end - cue.start).max(0.2),
        );
        clip.label = Some(Rgba::ASTRO_PINK);
        p.track_mut(track).unwrap().clips.push(clip);
        n += 1;
    }
    p.track_mut(track).unwrap().sort();
    Ok(n)
}

/// SRT de la pista de subtítulos (o de todos los títulos si no existe).
pub fn srt(p: &Project) -> String {
    let track = p
        .tracks
        .iter()
        .find(|t| t.kind == TrackKind::Text && t.name == CAPTION_TRACK)
        .or_else(|| p.tracks.iter().find(|t| t.kind == TrackKind::Text));
    let cues: Vec<(f64, f64, String)> = track
        .map(|t| {
            t.clips
                .iter()
                .filter_map(|c| c.text().map(|tx| (c.start, c.end(), tx.to_string())))
                .collect()
        })
        .unwrap_or_default();
    to_srt(&cues)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_from_words() {
        let mut p = Project::new("t");
        let a = p.add_asset(MediaAsset {
            id: 0,
            name: "v".into(),
            path: "v.mp4".into(),
            kind: MediaKind::Video,
            duration: 10.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            has_audio: true,
            proxy: None,
            beats: vec![],
            bpm: None,
            saliency: vec![],
            words: vec![
                Word {
                    start: 1.0,
                    end: 1.4,
                    text: "Hola".into(),
                },
                Word {
                    start: 1.4,
                    end: 1.9,
                    text: "luna.".into(),
                },
                Word {
                    start: 4.0,
                    end: 4.5,
                    text: "Adiós".into(),
                },
            ],
        });
        let c = p.append_asset(a, None).unwrap();
        p.trim_start(c, 0.5).unwrap();
        assert_eq!(generate(&mut p, 32).unwrap(), 2);
        let s = srt(&p);
        assert!(s.contains("Hola luna."));
        assert!(s.contains("00:00:01,000"));
    }
}
