//! Pruebas de extremo a extremo con FFmpeg real (se saltan si no está instalado).

use astrofilm_analysis::silence::SilenceOptions;
use astrofilm_core::*;
use astrofilm_media::*;
use std::path::PathBuf;
use std::process::Command;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("astrofilm-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

/// 4 s de vídeo de prueba con tono, salvo un silencio entre 1.5 s y 2.5 s.
fn make_clip(name: &str) -> Option<PathBuf> {
    ffmpeg::version()?;
    let out = tmp(name);
    let st = Command::new(ffmpeg::ffmpeg())
        .args(["-y", "-hide_banner", "-loglevel", "error"])
        .args([
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=25:duration=4",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=4",
        ])
        .args(["-af", "volume=enable='between(t,1.5,2.5)':volume=0"])
        .args([
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&out)
        .status()
        .ok()?;
    st.success().then_some(out)
}

#[test]
fn probe_silence_and_export() {
    let Some(clip) = make_clip("clip-a.mp4") else {
        eprintln!("FFmpeg no disponible: prueba omitida");
        return;
    };
    let mut p = Project::new("prueba");
    p.settings.width = 320;
    p.settings.height = 180;
    p.settings.fps = 25.0;
    let id = import(&mut p, &clip).unwrap();
    let a = p.asset(id).unwrap();
    assert_eq!((a.width, a.height), (320, 180));
    assert!((a.duration - 4.0).abs() < 0.2, "{}", a.duration);
    assert!(a.has_audio);
    p.append_asset(id, None).unwrap();

    let audio = AudioCache::new(48_000);
    let (n, saved) = ops::remove_silences(
        &mut p,
        &audio,
        SilenceOptions {
            min_duration: 0.4,
            padding: 0.05,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(n, 1);
    assert!((saved - 0.9).abs() < 0.2, "{saved}");
    assert!((p.duration() - 3.1).abs() < 0.25, "{}", p.duration());

    p.add_text("AstroFilm", 0.0, 1.0, TextStyle::astro(), None)
        .unwrap();
    let frames = MediaCache::default();
    let out = tmp("out.mp4");
    let mut last = 0;
    export(
        &p,
        &ExportSettings::new(&out, Preset::H264),
        &frames,
        &audio,
        &mut |i, _| {
            last = i;
            true
        },
    )
    .unwrap();
    assert!(last > 50, "last={last} dur={}", p.duration());
    let back = probe(&out).unwrap();
    assert!(
        (back.duration - p.duration()).abs() < 0.3,
        "{} vs {}",
        back.duration,
        p.duration()
    );
    assert!(back.has_audio);

    let strip = ops::filmstrip(p.asset(id).unwrap(), 4, 36).unwrap();
    assert_eq!(strip.2.len(), 4);
}

#[test]
fn vertical_variant_export() {
    let Some(clip) = make_clip("clip-b.mp4") else {
        return;
    };
    let mut p = Project::new("vertical");
    p.settings.width = 320;
    p.settings.height = 180;
    let id = import(&mut p, &clip).unwrap();
    p.append_asset(id, None).unwrap();
    ops::auto_reframe(&mut p).unwrap();
    assert!(!p.asset(id).unwrap().saliency.is_empty());
    let out = tmp("vertical.mp4");
    let mut s = ExportSettings::new(&out, Preset::H264);
    s.variant = Some(FormatVariant {
        name: "9:16".into(),
        width: 180,
        height: 320,
        reframe: true,
    });
    s.range = Some((0.0, 1.0));
    export(
        &p,
        &s,
        &MediaCache::default(),
        &AudioCache::new(48_000),
        &mut |_, _| true,
    )
    .unwrap();
    let back = probe(&out).unwrap();
    assert_eq!((back.width, back.height), (180, 320));
}
