//! Leer las propiedades de un archivo con ffprobe.

use crate::ffmpeg;
use anyhow::{Context, Result, bail};
use astrofilm_core::{MediaAsset, MediaKind};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn ratio(s: &str) -> f64 {
    match s.split_once('/') {
        Some((a, b)) => {
            let (a, b): (f64, f64) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(1.0));
            if b == 0.0 { 0.0 } else { a / b }
        }
        None => s.parse().unwrap_or(0.0),
    }
}

pub fn probe(path: &Path) -> Result<MediaAsset> {
    let out = Command::new(ffmpeg::ffprobe())
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_streams",
            "-show_format",
        ])
        .arg(path)
        .output()
        .with_context(|| "no se pudo ejecutar ffprobe (¿está FFmpeg instalado?)")?;
    if !out.status.success() {
        bail!(
            "ffprobe no reconoce «{}»: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let v: Value = serde_json::from_slice(&out.stdout)?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    let fmt_dur: f64 = v["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_image = matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff"
    );
    let (kind, width, height, fps) = match video {
        Some(s) => {
            let w = s["width"].as_u64().unwrap_or(0) as u32;
            let h = s["height"].as_u64().unwrap_or(0) as u32;
            let fps = ratio(s["avg_frame_rate"].as_str().unwrap_or("0"));
            let fps = if fps > 0.0 && fps < 1000.0 {
                fps
            } else {
                ratio(s["r_frame_rate"].as_str().unwrap_or("30"))
            };
            (
                if is_image {
                    MediaKind::Image
                } else {
                    MediaKind::Video
                },
                w,
                h,
                if fps > 0.0 { fps } else { 30.0 },
            )
        }
        None if audio.is_some() => (MediaKind::Audio, 0, 0, 0.0),
        None => bail!("«{}» no tiene vídeo ni audio", path.display()),
    };
    let duration = if kind == MediaKind::Image {
        3600.0
    } else {
        fmt_dur.max(0.04)
    };
    Ok(MediaAsset {
        id: 0,
        name,
        path: path.to_path_buf(),
        kind,
        duration,
        width,
        height,
        fps,
        has_audio: audio.is_some(),
        proxy: None,
        beats: vec![],
        bpm: None,
        saliency: vec![],
        words: vec![],
    })
}
