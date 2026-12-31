//! Hybrid AI router foundations for ZynkN (Level 0 heuristic -> Local lazy-load -> Cloud BYOK).

use serde::{Deserialize, Serialize};
use thiserror::Error;
use zynkn_core::normalize_omnibox_input;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiTier {
    /// Deterministic local heuristics (0 ms, 0 MB extra RAM).
    Heuristic,
    /// On-demand local model (ONNX / llama.cpp / Ollama) unloaded after idle timeout.
    LocalLazy,
    /// User-supplied cloud provider key stored in the OS keyring.
    CloudByok,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    Ollama,
    LlamaCpp,
    Gemini,
    Anthropic,
    OpenAi,
    OpenAiCompatible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConfig {
    pub local_idle_unload_secs: u64,
    pub block_in_incognito: bool,
    pub preferred_cloud: Option<ProviderKind>,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            local_idle_unload_secs: 300,
            block_in_incognito: true,
            preferred_cloud: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteDecision {
    Navigate(String),
    Command(String),
    DelegateTo { tier: AiTier, prompt: String },
}

#[derive(Debug, Error)]
pub enum AiError {
    #[error("AI context sharing is disabled in incognito workspaces")]
    IncognitoBlocked,
}

pub fn route_input(raw: &str, incognito: bool, _config: &AiConfig) -> Result<RouteDecision, AiError> {
    let trimmed = raw.trim();
    if let Some(prompt) = trimmed.strip_prefix('?') {
        if incognito {
            return Err(AiError::IncognitoBlocked);
        }
        return Ok(RouteDecision::DelegateTo {
            tier: AiTier::LocalLazy,
            prompt: prompt.trim().to_string(),
        });
    }
    if let Some(cmd) = trimmed.strip_prefix('>') {
        return Ok(RouteDecision::Command(cmd.trim().to_string()));
    }
    Ok(RouteDecision::Navigate(normalize_omnibox_input(trimmed)))
}
