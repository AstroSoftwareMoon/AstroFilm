//! Subtítulos: agrupar palabras en líneas legibles, exportar/importar SRT.

use crate::model::Word;

#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<Word>,
}

/// Agrupa palabras en frases de como mucho `max_chars` y `max_dur` segundos,
/// cortando en pausas largas y tras signos de puntuación.
pub fn group_words(words: &[Word], max_chars: usize, max_dur: f64) -> Vec<Cue> {
    let mut out = Vec::new();
    let mut cur: Vec<Word> = Vec::new();
    let flush = |cur: &mut Vec<Word>, out: &mut Vec<Cue>| {
        if let (Some(f), Some(l)) = (cur.first(), cur.last()) {
            let text = cur
                .iter()
                .map(|w| w.text.trim())
                .collect::<Vec<_>>()
                .join(" ");
            out.push(Cue {
                start: f.start,
                end: l.end,
                text,
                words: std::mem::take(cur),
            });
        }
        cur.clear();
    };
    for w in words {
        if let Some(last) = cur.last() {
            let len: usize = cur
                .iter()
                .map(|x| x.text.trim().chars().count() + 1)
                .sum::<usize>()
                + w.text.trim().chars().count();
            let gap = w.start - last.end;
            let ends_sentence = last.text.trim_end().ends_with(['.', '?', '!', '…', ',']);
            if len > max_chars
                || w.end - cur[0].start > max_dur
                || gap > 0.6
                || (ends_sentence && len > max_chars / 2)
            {
                flush(&mut cur, &mut out);
            }
        }
        cur.push(w.clone());
    }
    flush(&mut cur, &mut out);
    out
}

fn srt_time(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02},{:03}",
        ms / 3_600_000,
        (ms / 60_000) % 60,
        (ms / 1000) % 60,
        ms % 1000
    )
}

pub fn to_srt(cues: &[(f64, f64, String)]) -> String {
    let mut s = String::new();
    for (i, (a, b, text)) in cues.iter().enumerate() {
        s.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            srt_time(*a),
            srt_time(*b),
            text
        ));
    }
    s
}

fn parse_srt_time(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let mut parts = s.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

pub fn parse_srt(src: &str) -> Vec<(f64, f64, String)> {
    let mut out = Vec::new();
    for block in src.replace("\r\n", "\n").split("\n\n") {
        let mut lines = block.lines().filter(|l| !l.trim().is_empty());
        let first = lines.next();
        let timing = match first {
            Some(l) if l.contains("-->") => Some(l),
            Some(_) => lines.next(),
            None => None,
        };
        let Some(timing) = timing else { continue };
        let Some((a, b)) = timing.split_once("-->") else {
            continue;
        };
        let (Some(a), Some(b)) = (parse_srt_time(a), parse_srt_time(b)) else {
            continue;
        };
        let text = lines.collect::<Vec<_>>().join("\n");
        out.push((a, b, text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: f64, e: f64, t: &str) -> Word {
        Word {
            start: s,
            end: e,
            text: t.into(),
        }
    }

    #[test]
    fn groups_on_pauses_and_length() {
        let words = vec![
            w(0.0, 0.3, "Hola"),
            w(0.3, 0.6, "a"),
            w(0.6, 1.0, "todos."),
            w(2.0, 2.3, "Empezamos"),
            w(2.3, 2.6, "ya"),
        ];
        let cues = group_words(&words, 32, 5.0);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].text, "Hola a todos.");
    }

    #[test]
    fn srt_roundtrip() {
        let src = to_srt(&[
            (1.5, 3.25, "Hola".into()),
            (61.0, 62.0, "Adiós\nmundo".into()),
        ]);
        let back = parse_srt(&src);
        assert_eq!(back.len(), 2);
        assert!((back[0].0 - 1.5).abs() < 1e-6);
        assert_eq!(back[1].2, "Adiós\nmundo");
    }
}
