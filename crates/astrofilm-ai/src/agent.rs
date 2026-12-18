//! El copiloto: decide quién atiende la petición (reglas locales o un
//! modelo) y ejecuta las herramientas sobre una copia del proyecto.

use crate::local;
use crate::provider::{ProviderConfig, ProviderKind};
use crate::tools::Toolbox;
use anyhow::{Result, anyhow};
use astrofilm_core::{Id, TrackKind};
use serde_json::{Value, json};

#[derive(Debug, Clone, Default)]
pub struct Turn {
    pub user: String,
    pub assistant: String,
}

#[derive(Debug, Clone)]
pub enum AgentEvent {
    Text(String),
    ToolCall(String, Value),
    ToolResult(String, String),
    ToolError(String, String),
    Info(String),
}

/// Antepone la línea de tiempo al mensaje (solo estructura, nunca píxeles).
pub fn with_context(tb: &Toolbox, prompt: &str) -> String {
    format!(
        "<timeline>\n{}\n</timeline>\n<playhead>{:.2}</playhead>\n\n{}",
        astrofilm_core::summary::timeline_json(tb.project),
        tb.playhead,
        prompt
    )
}

/// Ejecuta las órdenes que el copiloto local ha entendido.
pub fn run_local(prompt: &str, tb: &mut Toolbox, on: &mut dyn FnMut(AgentEvent)) -> Result<String> {
    let intents = local::parse(prompt, tb.playhead);
    if intents.is_empty() {
        return Err(anyhow!(
            "No he entendido la orden sin conexión. Prueba con: «quita los silencios», «corta al ritmo», «versión vertical», \
             «subtítulos», «look cine», «transiciones eclipse», «normaliza el volumen»… o conecta un modelo (Claude u Ollama) en Ajustes → IA."
        ));
    }
    let mut done = Vec::new();
    for i in intents {
        let calls: Vec<(&str, Value)> = if i.tool == "__scenes" {
            let v1 = tb.project.main_track(TrackKind::Video);
            let ids: Vec<Id> = v1
                .and_then(|t| tb.project.track(t))
                .map(|t| t.clips.iter().map(|c| c.id).collect())
                .unwrap_or_default();
            ids.into_iter()
                .map(|c| ("detect_scenes", json!({"clip_id": c})))
                .collect()
        } else {
            vec![(i.tool, i.input)]
        };
        for (tool, input) in calls {
            on(AgentEvent::ToolCall(tool.into(), input.clone()));
            match tb.call(tool, &input) {
                Ok(out) => {
                    on(AgentEvent::ToolResult(tool.into(), out.clone()));
                    done.push(out);
                }
                Err(e) => {
                    on(AgentEvent::ToolError(tool.into(), e.to_string()));
                    done.push(format!("× {e}"));
                }
            }
        }
    }
    let text = format!("Hecho: {}.", done.join("; "));
    on(AgentEvent::Text(text.clone()));
    Ok(text)
}

/// Atiende una petición. Con un modelo configurado, prueba primero las
/// órdenes locales "seguras" solo si el modelo no está disponible.
pub fn run(
    cfg: &ProviderConfig,
    history: &[Turn],
    prompt: &str,
    tb: &mut Toolbox,
    on: &mut dyn FnMut(AgentEvent),
) -> Result<String> {
    match cfg.kind {
        ProviderKind::Local => run_local(prompt, tb, on),
        #[cfg(feature = "claude")]
        ProviderKind::Claude => crate::claude::run(cfg, history, prompt, tb, on),
        #[cfg(not(feature = "claude"))]
        ProviderKind::Claude => Err(anyhow!(
            "esta compilación no incluye Claude (feature «claude»)"
        )),
        ProviderKind::Ollama | ProviderKind::OpenAiCompatible => {
            crate::openai::run(cfg, history, prompt, tb, on)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astrofilm_core::Project;
    use astrofilm_media::AudioCache;

    #[test]
    fn local_title_flow() {
        let mut p = Project::new("t");
        let audio = AudioCache::new(48_000);
        let mut tb = Toolbox::new(&mut p, &audio);
        let mut events = Vec::new();
        let out = run(
            &ProviderConfig::default(),
            &[],
            "pon un título «Hola luna» y guarda versión «A»",
            &mut tb,
            &mut |e| events.push(e),
        )
        .unwrap();
        assert!(out.contains("Hola luna"), "{out}");
        assert_eq!(p.snapshots.len(), 1);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, AgentEvent::ToolCall(n, _) if n == "add_title"))
        );
    }

    #[test]
    fn local_unknown_is_error() {
        let mut p = Project::new("t");
        let audio = AudioCache::new(48_000);
        let mut tb = Toolbox::new(&mut p, &audio);
        assert!(
            run(
                &ProviderConfig::default(),
                &[],
                "cuéntame un chiste",
                &mut tb,
                &mut |_| {}
            )
            .is_err()
        );
    }
}
