//! `astrofilm-cli`: todo AstroFilm desde la terminal (scripts, CI, servidores).

use anyhow::{Context, Result, bail};
use astrofilm_ai::{AgentEvent, ProviderConfig, ProviderKind, Toolbox};
use astrofilm_core::Project;
use astrofilm_media::{AudioCache, ExportSettings, MediaCache, Preset};
use clap::{Parser, Subcommand};
use std::io::Write;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "astrofilm-cli",
    version,
    about = "AstroFilm sin interfaz: crea, edita con IA y exporta proyectos desde la terminal."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Crea un proyecto vacío.
    New {
        path: PathBuf,
        #[arg(long, default_value = "Proyecto")]
        name: String,
        /// Resolución, p. ej. 1920x1080 o 1080x1920.
        #[arg(long, default_value = "1920x1080")]
        size: String,
        #[arg(long, default_value_t = 30.0)]
        fps: f64,
    },
    /// Importa medios (y los pone al final de su pista con --append).
    Import {
        project: PathBuf,
        files: Vec<PathBuf>,
        #[arg(long)]
        append: bool,
    },
    /// Muestra la línea de tiempo en JSON.
    Info { project: PathBuf },
    /// Propiedades de un archivo de medio.
    Probe { file: PathBuf },
    /// Exporta el proyecto.
    Render {
        project: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        /// h264, h265, av1, prores, webm, gif, wav
        #[arg(long, default_value = "h264")]
        preset: String,
        /// Formato del proyecto, p. ej. "Vertical 9:16".
        #[arg(long)]
        format: Option<String>,
        #[arg(long, default_value_t = 70)]
        quality: u8,
        #[arg(long)]
        max_width: Option<u32>,
    },
    /// Guarda un fotograma como PNG.
    Frame {
        project: PathBuf,
        time: f64,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 1280)]
        width: u32,
    },
    /// Pide algo a la IA y guarda el resultado.
    Ai {
        project: PathBuf,
        prompt: String,
        /// local, claude, ollama, openai
        #[arg(long, default_value = "local")]
        provider: String,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        base_url: Option<String>,
        /// Mostrar sin guardar.
        #[arg(long)]
        dry_run: bool,
    },
    /// Transcribe un medio con un servidor compatible con Whisper.
    Transcribe {
        project: PathBuf,
        asset: u64,
        #[arg(long, default_value = "http://localhost:8080/v1")]
        url: String,
        #[arg(long, default_value = "whisper-1")]
        model: String,
        #[arg(long)]
        language: Option<String>,
    },
    /// Exporta los subtítulos como SRT.
    Srt {
        project: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Servidor MCP por stdio para agentes (Claude Desktop, Claude Code…).
    Mcp { project: Option<PathBuf> },
}

fn provider(name: &str, model: Option<String>, base_url: Option<String>) -> Result<ProviderConfig> {
    let kind = match name {
        "local" => ProviderKind::Local,
        "claude" | "anthropic" => ProviderKind::Claude,
        "ollama" => ProviderKind::Ollama,
        "openai" | "compatible" => ProviderKind::OpenAiCompatible,
        other => bail!("proveedor desconocido «{other}» (local, claude, ollama, openai)"),
    };
    Ok(ProviderConfig {
        kind,
        model: model.unwrap_or_default(),
        base_url: base_url.unwrap_or_default(),
        ..Default::default()
    })
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::New {
            path,
            name,
            size,
            fps,
        } => {
            let (w, h) = size.split_once('x').context("--size debe ser ANCHOxALTO")?;
            let mut p = Project::new(name);
            p.settings.width = w.parse()?;
            p.settings.height = h.parse()?;
            p.settings.fps = fps;
            p.save(&path)?;
            println!("✓ Proyecto creado: {}", path.display());
        }
        Cmd::Import {
            project,
            files,
            append,
        } => {
            let mut p = Project::load(&project)?;
            for f in files {
                let id = astrofilm_media::import(&mut p, &f)?;
                if append {
                    p.append_asset(id, None)?;
                }
                println!("✓ {} (medio {id})", f.display());
            }
            p.save(&project)?;
        }
        Cmd::Info { project } => {
            let p = Project::load(&project)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&astrofilm_core::summary::timeline_json(&p))?
            );
        }
        Cmd::Probe { file } => {
            let a = astrofilm_media::probe(&file)?;
            println!("{}", serde_json::to_string_pretty(&a)?);
        }
        Cmd::Render {
            project,
            output,
            preset,
            format,
            quality,
            max_width,
        } => {
            let p = Project::load(&project)?;
            let preset = Preset::parse(&preset).context("preset desconocido")?;
            let mut s = ExportSettings::new(&output, preset);
            s.quality = quality;
            s.max_width = max_width;
            if let Some(f) = format {
                s.variant = Some(
                    p.formats
                        .iter()
                        .find(|v| v.name == f)
                        .cloned()
                        .with_context(|| format!("no existe el formato «{f}»"))?,
                );
            }
            let start = std::time::Instant::now();
            astrofilm_media::export(
                &p,
                &s,
                &MediaCache::default(),
                &AudioCache::new(p.settings.sample_rate),
                &mut |i, n| {
                    if i % 10 == 0 || i == n {
                        eprint!("\r  {:>3}%  {i}/{n} fotogramas", i * 100 / n.max(1));
                        let _ = std::io::stderr().flush();
                    }
                    true
                },
            )?;
            eprintln!();
            println!(
                "✓ {} en {:.1}s",
                output.display(),
                start.elapsed().as_secs_f64()
            );
        }
        Cmd::Frame {
            project,
            time,
            output,
            width,
        } => {
            let p = Project::load(&project)?;
            let o = astrofilm_render::RenderOptions::for_project(&p, width);
            let f = astrofilm_render::render(&p, time, &o, &MediaCache::default());
            astrofilm_ai::mcp::save_png(&output, f.width, f.height, &f.to_rgba8())?;
            println!("✓ {}", output.display());
        }
        Cmd::Ai {
            project,
            prompt,
            provider: prov,
            model,
            base_url,
            dry_run,
        } => {
            let mut p = Project::load(&project)?;
            let cfg = provider(&prov, model, base_url)?;
            let audio = AudioCache::new(p.settings.sample_rate);
            let mut tb = Toolbox::new(&mut p, &audio);
            let res = astrofilm_ai::run(&cfg, &[], &prompt, &mut tb, &mut |e| match e {
                AgentEvent::ToolCall(n, a) => eprintln!("  → {n} {a}"),
                AgentEvent::ToolResult(_, r) => eprintln!("    ✓ {r}"),
                AgentEvent::ToolError(_, r) => eprintln!("    ✗ {r}"),
                AgentEvent::Info(i) => eprintln!("  · {i}"),
                AgentEvent::Text(_) => {}
            })?;
            println!("{res}");
            if !dry_run {
                p.save(&project)?;
            }
        }
        Cmd::Transcribe {
            project,
            asset,
            url,
            model,
            language,
        } => {
            let mut p = Project::load(&project)?;
            let cfg = ProviderConfig {
                transcribe_url: url,
                transcribe_model: model,
                ..Default::default()
            };
            let n = astrofilm_ai::transcribe::transcribe_asset(
                &cfg,
                &mut p,
                asset,
                language.as_deref(),
            )?;
            p.save(&project)?;
            println!("✓ {n} palabras");
        }
        Cmd::Srt { project, output } => {
            let p = Project::load(&project)?;
            std::fs::write(&output, astrofilm_ai::captions::srt(&p))?;
            println!("✓ {}", output.display());
        }
        Cmd::Mcp { project } => {
            let mut s = astrofilm_ai::mcp::Server::new(project)?;
            let stdin = std::io::stdin();
            s.serve(stdin.lock(), std::io::stdout())?;
        }
    }
    Ok(())
}
