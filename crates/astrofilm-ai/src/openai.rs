//! Proveedores con API compatible con OpenAI (Ollama, LM Studio, llama.cpp,
//! vLLM, OpenRouter, Groq, OpenAI…): `POST /chat/completions` con `tools`.

use crate::agent::{AgentEvent, Turn};
use crate::provider::ProviderConfig;
use crate::tools::{SYSTEM_PROMPT, Toolbox, specs};
use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use std::time::Duration;

pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .user_agent("AstroFilm")
        .build()
        .into()
}

pub fn run(
    cfg: &ProviderConfig,
    history: &[Turn],
    prompt: &str,
    tb: &mut Toolbox,
    on: &mut dyn FnMut(AgentEvent),
) -> Result<String> {
    let url = format!("{}/chat/completions", cfg.base_url());
    let tools: Vec<Value> = specs()
        .into_iter()
        .map(|s| json!({"type": "function", "function": {"name": s.name, "description": s.description, "parameters": s.schema}}))
        .collect();
    let mut messages = vec![json!({"role": "system", "content": SYSTEM_PROMPT})];
    for t in history {
        messages.push(json!({"role": "user", "content": t.user}));
        if !t.assistant.is_empty() {
            messages.push(json!({"role": "assistant", "content": t.assistant}));
        }
    }
    messages.push(json!({"role": "user", "content": crate::agent::with_context(tb, prompt)}));
    let http = agent();
    let mut last_text = String::new();
    for _ in 0..12 {
        let body = json!({"model": cfg.model(), "messages": messages, "tools": tools, "tool_choice": "auto", "stream": false});
        let mut req = http.post(&url).header("Content-Type", "application/json");
        if let Some(k) = cfg.api_key() {
            req = req.header("Authorization", &format!("Bearer {k}"));
        }
        let mut resp = req
            .send_json(&body)
            .with_context(|| format!("no se pudo conectar con {url}"))?;
        let status = resp.status();
        let v: Value = resp.body_mut().read_json().context("respuesta no válida")?;
        if !status.is_success() {
            let msg = v["error"]["message"]
                .as_str()
                .or(v["error"].as_str())
                .unwrap_or("error desconocido");
            return Err(anyhow!(
                "{} respondió {}: {msg}",
                cfg.kind.short(),
                status.as_u16()
            ));
        }
        let msg = v["choices"][0]["message"].clone();
        let text = msg["content"].as_str().unwrap_or_default().to_string();
        if !text.trim().is_empty() {
            on(AgentEvent::Text(text.clone()));
            last_text = text;
        }
        let calls = msg["tool_calls"].as_array().cloned().unwrap_or_default();
        if calls.is_empty() {
            return Ok(last_text);
        }
        messages.push(msg.clone());
        for call in calls {
            let name = call["function"]["name"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let args_raw = &call["function"]["arguments"];
            let args: Value = match args_raw {
                Value::String(s) => serde_json::from_str(s).unwrap_or(json!({})),
                Value::Object(_) => args_raw.clone(),
                _ => json!({}),
            };
            on(AgentEvent::ToolCall(name.clone(), args.clone()));
            let content = match tb.call(&name, &args) {
                Ok(out) => {
                    on(AgentEvent::ToolResult(name.clone(), out.clone()));
                    out
                }
                Err(e) => {
                    on(AgentEvent::ToolError(name.clone(), e.to_string()));
                    format!("ERROR: {e}")
                }
            };
            messages.push(json!({"role": "tool", "tool_call_id": call["id"], "name": name, "content": content}));
        }
    }
    Ok(last_text)
}

/// Lista los modelos instalados en Ollama (`/api/tags`).
pub fn ollama_models(base_url: &str) -> Result<Vec<String>> {
    let root = base_url.trim_end_matches('/').trim_end_matches("/v1");
    let mut r = agent().get(&format!("{root}/api/tags")).call()?;
    let v: Value = r.body_mut().read_json()?;
    Ok(v["models"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| m["name"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default())
}
