//! Transcripción palabra a palabra con cualquier servidor compatible con
//! Whisper (`/v1/audio/transcriptions`): whisper.cpp, faster-whisper-server,
//! Speaches, Groq u OpenAI. El audio se envía como WAV mono a 16 kHz.

use crate::provider::ProviderConfig;
use anyhow::{Context, Result, anyhow, bail};
use astrofilm_core::{Id, Project, Word};
use astrofilm_media::ffmpeg;
use serde_json::Value;
use std::process::Stdio;

fn wav16k(path: &std::path::Path) -> Result<Vec<u8>> {
    let out = ffmpeg::cmd()
        .arg("-i")
        .arg(path)
        .args([
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-c:a",
            "pcm_s16le",
            "-f",
            "wav",
            "-",
        ])
        .stderr(Stdio::null())
        .output()?;
    if out.stdout.len() < 100 {
        bail!("no se pudo extraer el audio");
    }
    Ok(out.stdout)
}

fn multipart(fields: &[(&str, &str)], file: &[u8], boundary: &str) -> Vec<u8> {
    let mut b = Vec::new();
    for (k, v) in fields {
        b.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    b.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes(),
    );
    b.extend_from_slice(file);
    b.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    b
}

/// Convierte la respuesta `verbose_json` en palabras.
pub fn parse_words(v: &Value) -> Vec<Word> {
    let mut out = Vec::new();
    if let Some(ws) = v["words"].as_array() {
        for w in ws {
            if let (Some(s), Some(e), Some(t)) =
                (w["start"].as_f64(), w["end"].as_f64(), w["word"].as_str())
            {
                out.push(Word {
                    start: s,
                    end: e,
                    text: t.trim().to_string(),
                });
            }
        }
    }
    if out.is_empty() {
        // Solo segmentos: repartir el tiempo entre palabras.
        for seg in v["segments"].as_array().into_iter().flatten() {
            let (Some(s), Some(e), Some(t)) = (
                seg["start"].as_f64(),
                seg["end"].as_f64(),
                seg["text"].as_str(),
            ) else {
                continue;
            };
            let words: Vec<&str> = t.split_whitespace().collect();
            let n = words.len().max(1) as f64;
            for (i, w) in words.iter().enumerate() {
                out.push(Word {
                    start: s + (e - s) * i as f64 / n,
                    end: s + (e - s) * (i + 1) as f64 / n,
                    text: (*w).to_string(),
                });
            }
        }
    }
    out
}

/// Transcribe un medio y guarda las palabras en él. Devuelve cuántas.
pub fn transcribe_asset(
    cfg: &ProviderConfig,
    p: &mut Project,
    asset: Id,
    language: Option<&str>,
) -> Result<usize> {
    let a = p
        .asset(asset)
        .ok_or_else(|| anyhow!("no existe el medio {asset}"))?
        .clone();
    if !a.has_audio {
        bail!("«{}» no tiene audio", a.name);
    }
    let wav = wav16k(&a.path)?;
    let boundary = "astrofilm-boundary-7MA4YWxkTrZu0gW";
    let mut fields = vec![
        ("model", cfg.transcribe_model.as_str()),
        ("response_format", "verbose_json"),
        ("timestamp_granularities[]", "word"),
    ];
    if let Some(l) = language {
        fields.push(("language", l));
    }
    let body = multipart(&fields, &wav, boundary);
    let url = format!(
        "{}/audio/transcriptions",
        cfg.transcribe_url.trim_end_matches('/')
    );
    let mut req = crate::openai::agent().post(&url).header(
        "Content-Type",
        &format!("multipart/form-data; boundary={boundary}"),
    );
    if let Some(k) = cfg.api_key() {
        req = req.header("Authorization", &format!("Bearer {k}"));
    }
    let mut r = req
        .send(&body[..])
        .with_context(|| format!("no se pudo conectar con {url}"))?;
    if !r.status().is_success() {
        bail!(
            "el servidor de transcripción respondió {}",
            r.status().as_u16()
        );
    }
    let v: Value = r.body_mut().read_json()?;
    let words = parse_words(&v);
    let n = words.len();
    p.asset_mut(asset).unwrap().words = words;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_words_and_segments() {
        let v = json!({"words": [{"word": " Hola", "start": 0.1, "end": 0.4}]});
        assert_eq!(parse_words(&v)[0].text, "Hola");
        let v = json!({"segments": [{"start": 0.0, "end": 1.0, "text": "uno dos"}]});
        let w = parse_words(&v);
        assert_eq!(w.len(), 2);
        assert!((w[1].start - 0.5).abs() < 1e-9);
    }
}
