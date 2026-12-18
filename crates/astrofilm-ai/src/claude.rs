//! Claude (Anthropic) con el SDK oficial de Rust y bucle de herramientas manual.
//!
//! - Modelo por defecto: `claude-opus-5-5` (configurable).
//! - Respaldo en el servidor (`fallbacks: "default"`): si un clasificador de
//!   seguridad rechaza la petición, la API reintenta con el modelo de respaldo.
//! - Credenciales: `ANTHROPIC_API_KEY`, `ant auth login` o la clave de sesión.

use crate::agent::{AgentEvent, Turn};
use crate::provider::ProviderConfig;
use crate::tools::{SYSTEM_PROMPT, Toolbox, specs};
use anthropic::types::beta::messages::{
    BetaContentBlock, BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig,
    BetaStopReason, BetaTool, BetaToolInputSchema, MessageCreateParams,
};
use anthropic::{Client, ClientBuilder};
use anyhow::{Context, Result, anyhow};

fn client(cfg: &ProviderConfig) -> Result<Client> {
    let mut b = match cfg.api_key.clone().filter(|k| !k.is_empty()) {
        Some(k) => Client::builder().api_key(k),
        None => ClientBuilder::from_env(),
    };
    if !cfg.base_url.trim().is_empty() {
        b = b.base_url(cfg.base_url.trim());
    }
    b.build().map_err(|e| anyhow!("no hay credenciales de Claude ({e}). Exporta ANTHROPIC_API_KEY o ejecuta `ant auth login`."))
}

fn tools() -> Result<Vec<BetaTool>> {
    specs()
        .into_iter()
        .map(|s| {
            let schema = BetaToolInputSchema::try_from(s.schema.clone())
                .map_err(|e| anyhow!("esquema de {}: {e}", s.name))?;
            Ok(BetaTool::new(s.name, schema).description(s.description))
        })
        .collect()
}

pub fn run(
    cfg: &ProviderConfig,
    history: &[Turn],
    prompt: &str,
    tb: &mut Toolbox,
    on: &mut dyn FnMut(AgentEvent),
) -> Result<String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(run_async(cfg, history, prompt, tb, on))
}

async fn run_async(
    cfg: &ProviderConfig,
    history: &[Turn],
    prompt: &str,
    tb: &mut Toolbox<'_>,
    on: &mut dyn FnMut(AgentEvent),
) -> Result<String> {
    let client = client(cfg)?;
    let mut messages: Vec<BetaMessageParam> = Vec::new();
    for t in history {
        messages.push(BetaMessageParam::user(t.user.as_str()));
        if !t.assistant.is_empty() {
            messages.push(BetaMessageParam::assistant(t.assistant.as_str()));
        }
    }
    messages.push(BetaMessageParam::user(crate::agent::with_context(
        tb, prompt,
    )));
    let mut params = MessageCreateParams::new(cfg.model(), messages, 16_000)
        .system(SYSTEM_PROMPT)
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);
    for t in tools()? {
        params = params.add_tool(t);
    }

    let mut final_text = String::new();
    for _turn in 0..12 {
        let mut reply = client
            .beta()
            .messages()
            .create(&params)
            .await
            .context("error al llamar a Claude")?;
        // Lo anterior a un bloque `fallback` viene del modelo que rechazó: fuera.
        if let Some(i) = reply.content.iter().rposition(|b| b.kind() == "fallback") {
            reply.content = reply.content.split_off(i);
            on(AgentEvent::Info(
                "Claude usó el modelo de respaldo para esta respuesta.".into(),
            ));
        }
        reply
            .content
            .retain(|b| !matches!(b, BetaContentBlock::Text(t) if t.text.is_empty()));
        let text = reply.text();
        if !text.trim().is_empty() {
            on(AgentEvent::Text(text.clone()));
            final_text = text;
        }
        match reply.stop_reason {
            Some(BetaStopReason::ToolUse) => {
                let calls: Vec<_> = reply.tool_uses().cloned().collect();
                let results: Vec<_> = calls
                    .iter()
                    .map(|call| {
                        on(AgentEvent::ToolCall(
                            call.name.clone(),
                            serde_json::to_value(&call.input).unwrap_or_default(),
                        ));
                        let input = serde_json::to_value(&call.input).unwrap_or_default();
                        match tb.call(&call.name, &input) {
                            Ok(out) => {
                                on(AgentEvent::ToolResult(call.name.clone(), out.clone()));
                                call.result(out)
                            }
                            Err(e) => {
                                on(AgentEvent::ToolError(call.name.clone(), e.to_string()));
                                call.error_result(e.to_string())
                            }
                        }
                    })
                    .collect();
                params = params
                    .add_message(reply)
                    .add_message(BetaMessageParam::user(results));
            }
            Some(BetaStopReason::PauseTurn) => params = params.add_message(reply),
            Some(BetaStopReason::Refusal) => {
                return Err(anyhow!("Claude no ha querido hacer esta petición."));
            }
            Some(BetaStopReason::MaxTokens) => return Ok(final_text + "\n(respuesta cortada)"),
            _ => return Ok(final_text),
        }
    }
    Ok(final_text)
}
