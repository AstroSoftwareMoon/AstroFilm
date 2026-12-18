//! Copiloto local: entiende órdenes habituales en español (e inglés) sin
//! ningún modelo de IA. Funciona sin conexión y es instantáneo. Cuando hay un
//! modelo configurado, lo que no entiende se le pasa a él.

use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Intent {
    pub tool: &'static str,
    pub input: Value,
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' => 'a',
            'é' | 'è' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

/// Primer número que aparece (admite "1,5" y "1.5").
fn number(s: &str) -> Option<f64> {
    let mut cur = String::new();
    for ch in s.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_digit()
            || ((ch == '.' || ch == ',') && !cur.is_empty())
            || (ch == '-' && cur.is_empty())
        {
            cur.push(if ch == ',' { '.' } else { ch });
        } else if !cur.is_empty() {
            let c = cur.trim_end_matches('.');
            if let Ok(v) = c.parse() {
                return Some(v);
            }
            cur.clear();
        }
    }
    None
}

/// Texto entre comillas.
fn quoted(s: &str) -> Option<String> {
    for (a, b) in [('"', '"'), ('«', '»'), ('“', '”'), ('\'', '\'')] {
        if let Some(i) = s.find(a) {
            let rest = &s[i + a.len_utf8()..];
            if let Some(j) = rest.find(b) {
                return Some(rest[..j].to_string());
            }
        }
    }
    None
}

fn has(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}

/// Interpreta una frase (puede encadenar varias órdenes con "y", "luego", ",").
pub fn parse(text: &str, playhead: f64) -> Vec<Intent> {
    let mut out = Vec::new();
    // Trocear respetando comillas.
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    // Frases que contienen separadores y no deben partirse.
    let mut protected = text.to_string();
    for (from, to) in [
        ("blanco y negro", "byn"),
        ("Blanco y negro", "byn"),
        ("black and white", "byn"),
        ("Black and white", "byn"),
    ] {
        protected = protected.replace(from, to);
    }
    let raw: Vec<char> = protected.chars().collect();
    let mut i = 0;
    while i < raw.len() {
        let c = raw[i];
        match c {
            '«' | '“' => in_q = true,
            '»' | '”' => in_q = false,
            '"' => in_q = !in_q,
            _ => {}
        }
        let rest: String = raw[i..].iter().collect();
        let sep = !in_q
            && (c == ',' && !raw.get(i + 1).is_some_and(|n| n.is_ascii_digit())
                || c == ';'
                || rest.starts_with(" y ")
                || rest.starts_with(" luego ")
                || rest.starts_with(" despues ")
                || rest.starts_with(" después ")
                || rest.starts_with(" and ")
                || rest.starts_with(" then "));
        if sep {
            parts.push(std::mem::take(&mut cur));
            // saltar la palabra separadora
            if c == ' ' {
                let skip = rest[1..].find(' ').map(|k| k + 1).unwrap_or(0);
                i += rest[..skip].chars().count();
            }
        } else {
            cur.push(c);
        }
        i += 1;
    }
    parts.push(cur);

    for part in parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        let s = norm(part);
        let n = number(&s);
        let intent = if has(&s, &["silencio", "silence", "pausas", "dead air"]) {
            Some(Intent {
                tool: "remove_silences",
                input: json!({}),
            })
        } else if has(
            &s,
            &["ritmo", "beat", "musica corta", "al compas", "compas"],
        ) {
            Some(Intent {
                tool: "cut_to_beat",
                input: match n {
                    Some(x) if x >= 1.0 => json!({"beats_per_cut": x as u64}),
                    _ => json!({}),
                },
            })
        } else if has(&s, &["vertical", "9:16", "tiktok", "reels", "shorts"]) {
            Some(Intent {
                tool: "auto_reframe",
                input: json!({"aspect": "9:16"}),
            })
        } else if has(&s, &["cuadrado", "1:1", "square"]) {
            Some(Intent {
                tool: "auto_reframe",
                input: json!({"aspect": "1:1"}),
            })
        } else if has(&s, &["subtitul", "caption", "karaoke"]) {
            Some(Intent {
                tool: "generate_captions",
                input: json!({}),
            })
        } else if has(
            &s,
            &[
                "normaliza",
                "loudness",
                "lufs",
                "volumen para youtube",
                "sonoridad",
            ],
        ) {
            Some(Intent {
                tool: "normalize_loudness",
                input: json!({"target_lufs": n.filter(|v| *v < 0.0).unwrap_or(-14.0)}),
            })
        } else if has(
            &s,
            &[
                "duck",
                "baja la musica",
                "bajar la musica",
                "musica cuando habl",
            ],
        ) {
            Some(Intent {
                tool: "auto_duck",
                input: json!({}),
            })
        } else if has(&s, &["escena", "scene", "cambios de plano"]) {
            Some(Intent {
                tool: "__scenes",
                input: json!({}),
            })
        } else if has(
            &s,
            &["transici", "transition", "fundido", "eclipse", "cortinilla"],
        ) {
            let kind = if s.contains("eclipse") || s.contains("luna") {
                "eclipse"
            } else if s.contains("negro") || s.contains("black") {
                "dip_to_black"
            } else if s.contains("blanco") || s.contains("white") {
                "dip_to_white"
            } else if s.contains("cortinilla") || s.contains("wipe") {
                "wipe_left"
            } else if s.contains("zoom") {
                "zoom"
            } else if s.contains("desliz") || s.contains("slide") {
                "slide_left"
            } else {
                "crossfade"
            };
            Some(Intent {
                tool: "add_transition",
                input: json!({"kind": kind, "duration": n.filter(|v| *v > 0.0 && *v < 5.0).unwrap_or(0.6)}),
            })
        } else if has(&s, &["titulo", "title", "rotulo", "texto"]) {
            let text = quoted(part).unwrap_or_else(|| "AstroFilm".into());
            Some(Intent {
                tool: "add_title",
                input: json!({"text": text, "start": playhead, "duration": 3.0, "style": "astro", "animation": "pop"}),
            })
        } else if has(&s, &["byn", "b/n", "monocromo"]) {
            Some(Intent {
                tool: "apply_look",
                input: json!({"look": "bn"}),
            })
        } else if has(
            &s,
            &[
                "look", "estilo", "color", "cinemat", "calido", "frio", "vintage", "retro",
            ],
        ) {
            let look = [
                "astro", "cine", "calido", "frio", "vintage", "vivo", "noche",
            ]
            .into_iter()
            .find(|l| s.contains(l))
            .or_else(|| {
                if s.contains("cinemat") || s.contains("pelicula") {
                    Some("cine")
                } else {
                    None
                }
            })
            .or_else(|| {
                if s.contains("retro") {
                    Some("vintage")
                } else {
                    None
                }
            })
            .unwrap_or("astro");
            Some(Intent {
                tool: "apply_look",
                input: json!({"look": look}),
            })
        } else if has(&s, &["corta", "cortar", "split", "parte aqui", "divide"]) {
            Some(Intent {
                tool: "split",
                input: json!({"time": n.unwrap_or(playhead)}),
            })
        } else if has(&s, &["huecos", "gaps"]) {
            Some(Intent {
                tool: "close_gaps",
                input: json!({}),
            })
        } else if has(&s, &["marcador", "marker", "nota"]) {
            Some(Intent {
                tool: "add_marker",
                input: json!({"time": n.unwrap_or(playhead), "label": quoted(part).unwrap_or_else(|| "Nota".into())}),
            })
        } else if has(
            &s,
            &[
                "guarda version",
                "guardar version",
                "save version",
                "version",
            ],
        ) {
            Some(Intent {
                tool: "save_version",
                input: json!({"name": quoted(part).unwrap_or_else(|| "Versión".into())}),
            })
        } else {
            None
        };
        if let Some(i) = intent {
            out.push(i);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_chain() {
        let i = parse(
            "Quita los silencios, corta al ritmo y ponle un título \"Verano 2026\"",
            4.0,
        );
        let tools: Vec<&str> = i.iter().map(|x| x.tool).collect();
        assert_eq!(tools, vec!["remove_silences", "cut_to_beat", "add_title"]);
        assert_eq!(i[2].input["text"], "Verano 2026");
        assert_eq!(i[2].input["start"], 4.0);
    }

    #[test]
    fn looks_and_formats() {
        assert_eq!(parse("hazlo en blanco y negro", 0.0)[0].input["look"], "bn");
        assert_eq!(
            parse("dale un look cinematográfico", 0.0)[0].input["look"],
            "cine"
        );
        assert_eq!(
            parse("versión vertical para TikTok", 0.0)[0].tool,
            "auto_reframe"
        );
        assert_eq!(
            parse("transiciones eclipse de 1,5 s", 0.0)[0].input["kind"],
            "eclipse"
        );
        assert_eq!(
            parse("transiciones eclipse de 1,5 s", 0.0)[0].input["duration"],
            1.5
        );
        assert_eq!(
            parse("normaliza a -16 LUFS", 0.0)[0].input["target_lufs"],
            -16.0
        );
        assert!(parse("¿qué tal el tiempo?", 0.0).is_empty());
    }

    #[test]
    fn numbers() {
        assert_eq!(number("corta en 12,5 segundos"), Some(12.5));
        assert_eq!(number("sin números"), None);
    }
}
