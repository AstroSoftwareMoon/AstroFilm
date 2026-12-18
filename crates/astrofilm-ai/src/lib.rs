//! # astrofilm-ai
//!
//! La IA de AstroFilm, pensada para que la decidas tú:
//!
//! - **Copiloto local** (`local`): entiende órdenes habituales sin ningún modelo ni conexión.
//! - **Claude** (`claude`): con el SDK oficial de Anthropic para Rust.
//! - **Ollama y compatibles con OpenAI** (`openai`): modelos en tu propio equipo o en cualquier servidor.
//! - **Transcripción** (`transcribe`): cualquier servidor compatible con Whisper.
//! - **Servidor MCP** (`mcp`): deja que un agente externo edite tus proyectos.
//!
//! Todos usan el mismo catálogo de herramientas (`tools`), y cada petición se
//! deshace de una sola vez.

pub mod agent;
pub mod captions;
#[cfg(feature = "claude")]
pub mod claude;
pub mod local;
pub mod mcp;
pub mod openai;
pub mod provider;
pub mod tools;
pub mod transcribe;

pub use agent::{AgentEvent, Turn, run};
pub use provider::{ProviderConfig, ProviderKind};
pub use tools::Toolbox;
