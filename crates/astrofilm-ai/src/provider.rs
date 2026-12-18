//! Configuración de proveedores de IA. Todo es opcional: sin configurar nada,
//! AstroFilm usa el copiloto local, que no se conecta a ningún sitio.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// Sin red: reglas locales.
    #[default]
    Local,
    /// Claude, de Anthropic (SDK oficial de Rust).
    Claude,
    /// Ollama en tu equipo (API compatible con OpenAI).
    Ollama,
    /// Cualquier servidor compatible con la API de OpenAI (LM Studio,
    /// llama.cpp, vLLM, OpenRouter, Groq, OpenAI…).
    OpenAiCompatible,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 4] = [
        ProviderKind::Local,
        ProviderKind::Claude,
        ProviderKind::Ollama,
        ProviderKind::OpenAiCompatible,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ProviderKind::Local => "Copiloto local (sin conexión)",
            ProviderKind::Claude => "Claude (Anthropic)",
            ProviderKind::Ollama => "Ollama (modelo en tu PC)",
            ProviderKind::OpenAiCompatible => "Compatible con OpenAI",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            ProviderKind::Local => "Local",
            ProviderKind::Claude => "Claude",
            ProviderKind::Ollama => "Ollama",
            ProviderKind::OpenAiCompatible => "OpenAI-compatible",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub kind: ProviderKind,
    /// Modelo (vacío = el predeterminado del proveedor).
    #[serde(default)]
    pub model: String,
    /// URL base (para Ollama / compatibles).
    #[serde(default)]
    pub base_url: String,
    /// Variable de entorno con la clave (no se guarda la clave en disco).
    #[serde(default)]
    pub api_key_env: String,
    /// Clave en memoria para esta sesión (nunca se serializa).
    #[serde(skip)]
    pub api_key: Option<String>,
    /// Servidor de transcripción compatible con Whisper (`/v1/audio/transcriptions`).
    #[serde(default)]
    pub transcribe_url: String,
    #[serde(default)]
    pub transcribe_model: String,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            kind: ProviderKind::Local,
            model: String::new(),
            base_url: String::new(),
            api_key_env: String::new(),
            api_key: None,
            transcribe_url: "http://localhost:8080/v1".into(),
            transcribe_model: "whisper-1".into(),
        }
    }
}

impl ProviderConfig {
    pub fn model(&self) -> String {
        if !self.model.trim().is_empty() {
            return self.model.trim().to_string();
        }
        match self.kind {
            ProviderKind::Claude => "claude-opus-5-5".into(),
            ProviderKind::Ollama => "qwen3:8b".into(),
            ProviderKind::OpenAiCompatible => "gpt-5-mini".into(),
            ProviderKind::Local => "reglas".into(),
        }
    }

    pub fn base_url(&self) -> String {
        if !self.base_url.trim().is_empty() {
            return self.base_url.trim().trim_end_matches('/').to_string();
        }
        match self.kind {
            ProviderKind::Ollama => "http://localhost:11434/v1".into(),
            ProviderKind::OpenAiCompatible => "https://api.openai.com/v1".into(),
            ProviderKind::Claude => "https://api.anthropic.com".into(),
            ProviderKind::Local => String::new(),
        }
    }

    pub fn key_env(&self) -> String {
        if !self.api_key_env.trim().is_empty() {
            return self.api_key_env.trim().into();
        }
        match self.kind {
            ProviderKind::Claude => "ANTHROPIC_API_KEY".into(),
            ProviderKind::OpenAiCompatible => "OPENAI_API_KEY".into(),
            _ => String::new(),
        }
    }

    pub fn api_key(&self) -> Option<String> {
        self.api_key.clone().filter(|k| !k.is_empty()).or_else(|| {
            let env = self.key_env();
            if env.is_empty() {
                None
            } else {
                std::env::var(env).ok().filter(|k| !k.is_empty())
            }
        })
    }

    /// Hosts a los que se conectará (para el panel de privacidad).
    pub fn endpoints(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.kind != ProviderKind::Local {
            v.push(self.base_url());
        }
        v
    }
}
