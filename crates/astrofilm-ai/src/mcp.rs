//! Servidor MCP (Model Context Protocol) por stdio: cualquier agente
//! compatible (Claude Desktop, Claude Code, Cursor…) puede editar un
//! proyecto de AstroFilm con las mismas herramientas que el copiloto.

use crate::provider::ProviderConfig;
use crate::tools::{Toolbox, specs};
use anyhow::{Context, Result, anyhow};
use astrofilm_core::{History, Project};
use astrofilm_media::{AudioCache, ExportSettings, MediaCache, Preset};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

pub const PROTOCOL_VERSION: &str = "2025-06-18";

pub struct Server {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub history: History,
    audio: AudioCache,
    frames: MediaCache,
    provider: ProviderConfig,
}

fn extra_tools() -> Vec<Value> {
    let o = |props: Value, req: &[&str]| json!({"type": "object", "properties": props, "required": req});
    vec![
        json!({"name": "new_project", "description": "Crea un proyecto vacío y lo guarda en path (.astrofilm).",
               "inputSchema": o(json!({"name": {"type": "string"}, "path": {"type": "string"}, "width": {"type": "integer"}, "height": {"type": "integer"}, "fps": {"type": "number"}}), &["path"])}),
        json!({"name": "open_project", "description": "Abre un proyecto .astrofilm.", "inputSchema": o(json!({"path": {"type": "string"}}), &["path"])}),
        json!({"name": "import_media", "description": "Importa un archivo de vídeo, audio o imagen; con append=true lo pone al final de su pista.",
               "inputSchema": o(json!({"path": {"type": "string"}, "append": {"type": "boolean"}}), &["path"])}),
        json!({"name": "export", "description": "Exporta el vídeo. preset: h264, h265, av1, prores, webm, gif, wav. format: nombre de un formato del proyecto (p. ej. 'Vertical 9:16').",
               "inputSchema": o(json!({"path": {"type": "string"}, "preset": {"type": "string"}, "format": {"type": "string"}, "quality": {"type": "integer"}}), &["path"])}),
        json!({"name": "render_frame", "description": "Guarda como PNG el fotograma en un instante (para revisar visualmente el montaje).",
               "inputSchema": o(json!({"time": {"type": "number"}, "path": {"type": "string"}, "width": {"type": "integer"}}), &["time", "path"])}),
        json!({"name": "transcribe", "description": "Transcribe un medio con el servidor Whisper configurado (ASTROFILM_WHISPER_URL).",
               "inputSchema": o(json!({"asset_id": {"type": "integer"}, "language": {"type": "string"}}), &["asset_id"])}),
        json!({"name": "undo", "description": "Deshace la última acción.", "inputSchema": o(json!({}), &[])}),
    ]
}

impl Server {
    pub fn new(path: Option<PathBuf>) -> Result<Self> {
        let project = match &path {
            Some(p) if p.exists() => {
                Project::load(p).with_context(|| format!("no se pudo abrir {}", p.display()))?
            }
            _ => Project::new("Proyecto MCP"),
        };
        let mut provider = ProviderConfig::default();
        if let Ok(u) = std::env::var("ASTROFILM_WHISPER_URL") {
            provider.transcribe_url = u;
        }
        Ok(Self {
            audio: AudioCache::new(project.settings.sample_rate),
            project,
            path,
            history: History::new(200),
            frames: MediaCache::default(),
            provider,
        })
    }

    fn save(&self) -> Result<()> {
        if let Some(p) = &self.path {
            self.project.save(p)?;
        }
        Ok(())
    }

    pub fn list_tools(&self) -> Value {
        let mut v: Vec<Value> = specs()
            .into_iter()
            .map(|s| json!({"name": s.name, "description": s.description, "inputSchema": s.schema}))
            .collect();
        v.extend(extra_tools());
        json!({ "tools": v })
    }

    pub fn call_tool(&mut self, name: &str, args: &Value) -> Result<String> {
        let str_arg = |k: &str| args.get(k).and_then(Value::as_str).map(String::from);
        match name {
            "new_project" => {
                let path = PathBuf::from(str_arg("path").context("falta path")?);
                let mut p = Project::new(str_arg("name").unwrap_or_else(|| "Proyecto".into()));
                if let Some(w) = args.get("width").and_then(Value::as_u64) {
                    p.settings.width = w as u32;
                }
                if let Some(h) = args.get("height").and_then(Value::as_u64) {
                    p.settings.height = h as u32;
                }
                if let Some(f) = args.get("fps").and_then(Value::as_f64) {
                    p.settings.fps = f;
                }
                p.save(&path)?;
                self.project = p;
                self.path = Some(path.clone());
                self.history = History::new(200);
                Ok(format!("proyecto creado en {}", path.display()))
            }
            "open_project" => {
                let path = PathBuf::from(str_arg("path").context("falta path")?);
                self.project = Project::load(&path)?;
                self.path = Some(path);
                self.frames.reset();
                Ok(format!(
                    "abierto «{}» ({:.1}s)",
                    self.project.name,
                    self.project.duration()
                ))
            }
            "import_media" => {
                let path = PathBuf::from(str_arg("path").context("falta path")?);
                let before = self.project.clone();
                let id = astrofilm_media::import(&mut self.project, &path)?;
                let mut msg = format!("medio {id} importado");
                if args.get("append").and_then(Value::as_bool).unwrap_or(true) {
                    let c = self.project.append_asset(id, None)?;
                    msg.push_str(&format!(" y añadido como clip {c}"));
                }
                self.history.push("Importar", before);
                self.save()?;
                Ok(msg)
            }
            "export" => {
                let path = PathBuf::from(str_arg("path").context("falta path")?);
                let preset = str_arg("preset")
                    .and_then(|p| Preset::parse(&p))
                    .unwrap_or(Preset::H264);
                let mut s = ExportSettings::new(&path, preset);
                if let Some(f) = str_arg("format") {
                    s.variant = Some(
                        self.project
                            .formats
                            .iter()
                            .find(|v| v.name == f)
                            .cloned()
                            .ok_or_else(|| anyhow!("no existe el formato «{f}»"))?,
                    );
                }
                if let Some(q) = args.get("quality").and_then(Value::as_u64) {
                    s.quality = q.min(100) as u8;
                }
                astrofilm_media::export(
                    &self.project,
                    &s,
                    &self.frames,
                    &self.audio,
                    &mut |_, _| true,
                )?;
                Ok(format!("exportado a {}", path.display()))
            }
            "render_frame" => {
                let t = args.get("time").and_then(Value::as_f64).unwrap_or(0.0);
                let path = PathBuf::from(str_arg("path").context("falta path")?);
                let w = args.get("width").and_then(Value::as_u64).unwrap_or(960) as u32;
                let o = astrofilm_render::RenderOptions::for_project(&self.project, w);
                let f = astrofilm_render::render(&self.project, t, &o, &self.frames);
                save_png(&path, f.width, f.height, &f.to_rgba8())?;
                Ok(format!("fotograma {t:.2}s guardado en {}", path.display()))
            }
            "transcribe" => {
                let id = args
                    .get("asset_id")
                    .and_then(Value::as_u64)
                    .context("falta asset_id")?;
                let before = self.project.clone();
                let n = crate::transcribe::transcribe_asset(
                    &self.provider,
                    &mut self.project,
                    id,
                    args.get("language").and_then(Value::as_str),
                )?;
                self.history.push("Transcribir", before);
                self.save()?;
                Ok(format!("{n} palabras transcritas"))
            }
            "undo" => {
                let l = self
                    .history
                    .undo(&mut self.project)
                    .ok_or_else(|| anyhow!("no hay nada que deshacer"))?;
                self.save()?;
                Ok(format!("deshecho: {l}"))
            }
            _ => {
                let before = self.project.clone();
                let out = {
                    let mut tb = Toolbox::new(&mut self.project, &self.audio);
                    tb.call(name, args)?
                };
                if self.project != before {
                    self.history.push(name, before);
                    self.save()?;
                }
                Ok(out)
            }
        }
    }

    /// Procesa un mensaje JSON-RPC. `None` para notificaciones.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let result: Result<Value, (i64, String)> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION),
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "astrofilm", "title": "AstroFilm", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Editor de vídeo AstroFilm. Usa get_timeline para ver ids. Los tiempos van en segundos. Cada cambio se guarda en el proyecto."
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(self.list_tools()),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                Ok(match self.call_tool(&name, &args) {
                    Ok(text) => {
                        json!({"content": [{"type": "text", "text": text}], "isError": false})
                    }
                    Err(e) => {
                        json!({"content": [{"type": "text", "text": format!("Error: {e}")}], "isError": true})
                    }
                })
            }
            m if m.starts_with("notifications/") => return None,
            _ => Err((-32601, format!("método desconocido: {method}"))),
        };
        let id = id?;
        Some(match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err((code, message)) => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
            }
        })
    }

    /// Bucle principal: una línea JSON por mensaje.
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let reply = match serde_json::from_str::<Value>(&line) {
                Ok(msg) => self.handle(&msg),
                Err(e) => Some(
                    json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}}),
                ),
            };
            if let Some(r) = reply {
                writeln!(output, "{r}")?;
                output.flush()?;
            }
        }
        Ok(())
    }
}

/// PNG mediante FFmpeg (evita otra dependencia de imagen).
pub fn save_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    use std::process::Stdio;
    let mut child = astrofilm_media::ffmpeg::cmd()
        .arg("-y")
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
        .arg(format!("{w}x{h}"))
        .args(["-i", "-", "-frames:v", "1"])
        .arg(path)
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    child.stdin.take().unwrap().write_all(rgba)?;
    if !child.wait()?.success() {
        return Err(anyhow!("no se pudo guardar {}", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_and_tools() {
        let mut s = Server::new(None).unwrap();
        let input = [
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "add_title", "arguments": {"text": "Hola", "start": 0, "duration": 2}}}),
            json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "undo", "arguments": {}}}),
            json!({"jsonrpc": "2.0", "id": 5, "method": "nope"}),
        ]
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join("\n");
        let mut out = Vec::new();
        s.serve(input.as_bytes(), &mut out).unwrap();
        let lines: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "astrofilm");
        assert!(lines[1]["result"]["tools"].as_array().unwrap().len() > 20);
        assert_eq!(lines[2]["result"]["isError"], false);
        assert!(
            lines[3]["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("deshecho")
        );
        assert_eq!(lines[4]["error"]["code"], -32601);
        assert_eq!(s.project.duration(), 0.0);
    }
}
