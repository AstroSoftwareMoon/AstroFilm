//! Descripción compacta de la línea de tiempo para la IA (y para depurar).
//! Solo estructura: nombres, tiempos y ajustes. Nunca píxeles ni audio.

use crate::model::*;
use serde_json::{Value, json};

pub fn timeline_json(p: &Project) -> Value {
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    json!({
        "project": p.name,
        "resolution": format!("{}x{}", p.settings.width, p.settings.height),
        "fps": p.settings.fps,
        "duration": r(p.duration()),
        "media": p.media.iter().map(|m| json!({
            "id": m.id, "name": m.name, "kind": m.kind, "duration": r(m.duration),
            "bpm": m.bpm, "beats": m.beats.len(), "has_transcript": !m.words.is_empty(),
        })).collect::<Vec<_>>(),
        "tracks": p.tracks.iter().map(|t| json!({
            "id": t.id, "name": t.name, "kind": t.kind, "muted": t.muted, "locked": t.locked,
            "clips": t.clips.iter().map(|c| {
                let mut v = json!({
                    "id": c.id, "name": c.name, "start": r(c.start), "end": r(c.end()),
                    "in": r(c.in_point), "speed": c.speed,
                });
                if let Some(text) = c.text() { v["text"] = json!(text); }
                if let Some(a) = c.asset() { v["asset"] = json!(a); }
                if !c.effects.is_empty() { v["effects"] = json!(c.effects.iter().map(|e| e.label()).collect::<Vec<_>>()); }
                if let Some(tr) = c.transition_in { v["transition_in"] = json!({"kind": tr.kind, "duration": tr.duration}); }
                v
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "markers": p.markers.iter().map(|m| json!({"time": r(m.time), "label": m.label})).collect::<Vec<_>>(),
    })
}

/// Transcripción de la línea de tiempo (texto con tiempos de la línea de tiempo).
pub fn transcript_text(p: &Project) -> String {
    let mut lines = Vec::new();
    for (t, c) in p.all_clips() {
        if t.muted || t.kind == TrackKind::Text {
            continue;
        }
        let Some(a) = c.asset().and_then(|a| p.asset(a)) else {
            continue;
        };
        let ws: Vec<&Word> = a
            .words
            .iter()
            .filter(|w| w.start >= c.in_point && w.end <= c.out_point())
            .collect();
        if ws.is_empty() {
            continue;
        }
        let mut line = String::new();
        for w in ws {
            let tt = c.timeline_time(w.start);
            if line.is_empty() {
                line.push_str(&format!("[{tt:.2}] "));
            }
            line.push_str(w.text.trim());
            line.push(' ');
        }
        lines.push(line.trim_end().to_string());
    }
    lines.join("\n")
}
