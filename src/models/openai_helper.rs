//! Helpers for OpenAI-compatible endpoints (including LM Studio on LAN host)
//! and a unified LLM factory shared across all agent modules.

use crate::models::ModelConfig;
use crate::models::config::{
    DEFAULT_HF_MODEL, DEFAULT_HF_OPENAI_BASE_URL, DEFAULT_LMSTUDIO_MODEL,
    DEFAULT_LMSTUDIO_OPENAI_BASE_URL, DEFAULT_OLLAMA_HOST,
};
use crate::{RalphError, Result};
use adk_rust::Llm;
use adk_rust::model::openai::OpenAIConfig;
use std::env;
use std::sync::Arc;

/// True when the model id refers to Gemma 3 4B served locally (e.g. LM Studio).
pub fn is_gemma_3_4b_model(model_name: &str) -> bool {
    model_name.to_lowercase().contains("gemma-3-4b")
}

/// Build [`OpenAIConfig`] for the given model: LM Studio (`localhost:53985/v1`) for Gemma 3 4B
/// (API key from `LM_STUDIO_API_KEY`, default `lm-studio`), otherwise standard OpenAI.
/// `OPENAI_BASE_URL` applies to non-Gemma models only so a developer `.env` aimed at OpenAI does not
/// override LM Studio for `gemma-3-4b*`.
pub fn openai_config_for_model(model_name: &str) -> Result<OpenAIConfig> {
    // Gemma 3 4B targets LM Studio locally; do not use `OPENAI_API_KEY` (often a cloud key) or
    // requests may get 401. Use `LM_STUDIO_API_KEY` if LM Studio requires a specific key.
    let api_key = if is_gemma_3_4b_model(model_name) {
        env::var("LM_STUDIO_API_KEY").unwrap_or_else(|_| "lm-studio".to_string())
    } else {
        env::var("OPENAI_API_KEY").map_err(|_| {
            RalphError::Configuration("OPENAI_API_KEY environment variable not set".into())
        })?
    };

    if is_gemma_3_4b_model(model_name) {
        let base =
            env::var("LM_STUDIO_BASE_URL").unwrap_or_else(|_| DEFAULT_LMSTUDIO_OPENAI_BASE_URL.to_string());
        return Ok(OpenAIConfig::compatible(api_key, base, model_name));
    }

    if let Ok(base) = env::var("OPENAI_BASE_URL") {
        return Ok(OpenAIConfig::compatible(api_key, base, model_name));
    }

    Ok(OpenAIConfig::new(api_key, model_name))
}

/// Return a fully-qualified Hugging Face model id.
///
/// If `model_name` already contains `/`, it is treated as `owner/model`.
/// Otherwise this combines `username` + `model_name` into `owner/model`.
pub fn qualify_hf_model_id(username: &str, model_name: &str) -> String {
    if model_name.contains('/') {
        model_name.to_string()
    } else {
        format!("{}/{}", username, model_name)
    }
}

/// Build [`OpenAIConfig`] for a local llama.cpp OpenAI-compatible wrapper that proxies to
/// Hugging Face Inference (e.g. a `llama-cli` + Python Transformers bridge).
///
/// Environment variables:
/// - `HF_TOKEN` (preferred) or `LM_STUDIO_API_KEY` for API key
/// - `HF_INFERENCE_OPENAI_BASE_URL` (default: `http://localhost:8080/v1`)
/// - `HF_INFERENCE_USERNAME` used when `model_name` is not fully qualified
pub fn hugging_face_inference_openai_config_for_model(model_name: &str) -> Result<OpenAIConfig> {
    let api_key = env::var("HF_TOKEN")
        .or_else(|_| env::var("LM_STUDIO_API_KEY"))
        .unwrap_or_else(|_| "hf-local".to_string());
    let base = env::var("HF_INFERENCE_OPENAI_BASE_URL")
        .unwrap_or_else(|_| DEFAULT_HF_OPENAI_BASE_URL.to_string());

    let effective_model_name = if model_name.trim().is_empty() {
        DEFAULT_HF_MODEL
    } else {
        model_name
    };

    let qualified_model = if effective_model_name.contains('/') {
        effective_model_name.to_string()
    } else {
        let username = env::var("HF_INFERENCE_USERNAME").map_err(|_| {
            RalphError::Configuration(
                "HF_INFERENCE_USERNAME must be set when using hugging-face-inference-provider with an unqualified model name".into(),
            )
        })?;
        qualify_hf_model_id(&username, effective_model_name)
    };

    Ok(OpenAIConfig::compatible(api_key, base, qualified_model))
}

/// Resolve a provider string, normalizing `lmstudio` / `lm_studio` → `openai`.
///
/// Returns `(effective_provider, is_lmstudio_alias)`.
pub fn resolve_provider(raw: &str) -> (&'static str, bool) {
    match raw.to_lowercase().as_str() {
        "lmstudio" | "lm_studio" | "lm-studio" => ("openai", true),
        "anthropic" => ("anthropic", false),
        "openai" => ("openai", false),
        "gemini" => ("gemini", false),
        "ollama" => ("ollama", false),
        "hugging-face-inference-provider" | "huggingface" | "hugging-face" | "hugging_face" => {
            ("hugging-face-inference-provider", false)
        }
        "llama-serve" | "llama_serve" | "llama.cpp" | "llama-cpp" | "llamacpp" => {
            ("llama-serve", false)
        }
        "perplexity" => ("perplexity", false),
        "opencode-zen" | "opencode_zen" | "opencodezen" => ("opencode-zen", false),
        _ => ("unknown", false),
    }
}

/// Create an LLM client from a [`ModelConfig`], supporting all providers
/// including `ollama` and `lmstudio` (alias for openai + LM Studio base URL).
///
/// Shared across prd_agent, architect_agent, loop_agent, and interactive/orchestrator.
pub async fn create_llm_from_config(config: &ModelConfig) -> Result<Arc<dyn Llm>> {
    let (effective_provider, is_lmstudio) = resolve_provider(&config.provider);

    let model: Arc<dyn Llm> = match effective_provider {
        "anthropic" => {
            use adk_rust::model::anthropic::{AnthropicClient, AnthropicConfig};

            let api_key = env::var("ANTHROPIC_API_KEY").map_err(|_| {
                RalphError::Configuration("ANTHROPIC_API_KEY environment variable not set".into())
            })?;
            let anthropic_config = AnthropicConfig::new(api_key, &config.model_name);
            let client = AnthropicClient::new(anthropic_config).map_err(|e| RalphError::Model {
                provider: "anthropic".into(),
                message: e.to_string(),
            })?;
            Arc::new(client)
        }
        "openai" => {
            use adk_rust::model::openai::OpenAIClient;

            let openai_config = if is_lmstudio {
                lmstudio_openai_config(&config.model_name)?
            } else {
                openai_config_for_model(&config.model_name)?
            };
            let client = OpenAIClient::new(openai_config).map_err(|e| RalphError::Model {
                provider: if is_lmstudio { "lmstudio" } else { "openai" }.into(),
                message: e.to_string(),
            })?;
            Arc::new(client)
        }
        "hugging-face-inference-provider" => {
            use adk_rust::model::openai::OpenAIClient;

            let openai_config = hugging_face_inference_openai_config_for_model(&config.model_name)?;
            let client = OpenAIClient::new(openai_config).map_err(|e| RalphError::Model {
                provider: "hugging-face-inference-provider".into(),
                message: e.to_string(),
            })?;
            Arc::new(client)
        }
        "llama-serve" => {
            use adk_rust::model::openai::OpenAIClient;
            let openai_config = llama_serve_openai_config(&config.model_name)?;
            let client = OpenAIClient::new(openai_config).map_err(|e| RalphError::Model {
                provider: "llama-serve".into(),
                message: e.to_string(),
            })?;
            Arc::new(client)
        }
        "perplexity" => {
            use adk_rust::model::openai::OpenAIClient;
            let openai_config = perplexity_openai_config(&config.model_name)?;
            let client = OpenAIClient::new(openai_config).map_err(|e| RalphError::Model {
                provider: "perplexity".into(),
                message: e.to_string(),
            })?;
            Arc::new(client)
        }
        "opencode-zen" => {
            use adk_rust::model::openai::OpenAIClient;
            let openai_config = opencode_zen_openai_config(&config.model_name)?;
            let client = OpenAIClient::new(openai_config).map_err(|e| RalphError::Model {
                provider: "opencode-zen".into(),
                message: e.to_string(),
            })?;
            Arc::new(client)
        }
        "gemini" => {
            use adk_rust::model::GeminiModel;

            let api_key = env::var("GEMINI_API_KEY")
                .or_else(|_| env::var("GOOGLE_API_KEY"))
                .map_err(|_| {
                    RalphError::Configuration(
                        "GEMINI_API_KEY or GOOGLE_API_KEY environment variable not set".into(),
                    )
                })?;
            let client =
                GeminiModel::new(api_key, &config.model_name).map_err(|e| RalphError::Model {
                    provider: "gemini".into(),
                    message: e.to_string(),
                })?;
            Arc::new(client)
        }
        "ollama" => {
            use adk_rust::model::ollama::{OllamaConfig, OllamaModel};

            let host = env::var("OLLAMA_HOST").unwrap_or_else(|_| DEFAULT_OLLAMA_HOST.to_string());
            let ollama_config = if !host.trim().is_empty() {
                OllamaConfig::with_host(host, &config.model_name)
            } else {
                OllamaConfig::new(&config.model_name)
            };
            let client = OllamaModel::new(ollama_config).map_err(|e| RalphError::Model {
                provider: "ollama".into(),
                message: e.to_string(),
            })?;
            Arc::new(client)
        }
        _ => {
            return Err(RalphError::Configuration(format!(
                "Unsupported model provider: '{}'. Supported: anthropic, openai, gemini, ollama, lmstudio, hugging-face-inference-provider, llama-serve, perplexity, opencode-zen",
                config.provider
            )));
        }
    };

    Ok(model)
}

/// Build [`OpenAIConfig`] for local llama.cpp OpenAI-compatible serving.
///
/// Environment variables:
/// - `LLAMA_SERVE_API_KEY` (default: `llama-serve`)
/// - `LLAMA_SERVE_OPENAI_BASE_URL` (default: `http://localhost:8080/v1`)
pub fn llama_serve_openai_config(model_name: &str) -> Result<OpenAIConfig> {
    let api_key = env::var("LLAMA_SERVE_API_KEY").unwrap_or_else(|_| "llama-serve".to_string());
    let base = env::var("LLAMA_SERVE_OPENAI_BASE_URL")
        .unwrap_or_else(|_| "http://localhost:8080/v1".to_string());
    Ok(OpenAIConfig::compatible(api_key, base, model_name))
}

/// Build [`OpenAIConfig`] for Perplexity API.
///
/// Environment variables:
/// - `PERPLEXITY_API_KEY` (required)
/// - `PERPLEXITY_OPENAI_BASE_URL` (default: `https://api.perplexity.ai`)
pub fn perplexity_openai_config(model_name: &str) -> Result<OpenAIConfig> {
    let api_key = env::var("PERPLEXITY_API_KEY").map_err(|_| {
        RalphError::Configuration("PERPLEXITY_API_KEY environment variable not set".into())
    })?;
    let base = env::var("PERPLEXITY_OPENAI_BASE_URL")
        .unwrap_or_else(|_| "https://api.perplexity.ai".to_string());
    Ok(OpenAIConfig::compatible(api_key, base, model_name))
}

/// Build [`OpenAIConfig`] for OpenCode Zen OpenAI-compatible serving.
///
/// Environment variables:
/// - `OPENCODE_ZEN_API_KEY` (default: `opencode-zen`)
/// - `OPENCODE_ZEN_OPENAI_BASE_URL` (default: `http://localhost:3210/v1`)
pub fn opencode_zen_openai_config(model_name: &str) -> Result<OpenAIConfig> {
    let api_key = env::var("OPENCODE_ZEN_API_KEY").unwrap_or_else(|_| "opencode-zen".to_string());
    let base = env::var("OPENCODE_ZEN_OPENAI_BASE_URL")
        .unwrap_or_else(|_| "http://localhost:3210/v1".to_string());
    Ok(OpenAIConfig::compatible(api_key, base, model_name))
}

/// Build [`OpenAIConfig`] for LM Studio specifically.
///
/// Uses `LM_STUDIO_API_KEY` (default `lm-studio`) and `LM_STUDIO_OPENAI_BASE_URL`
/// (default `http://localhost:53985/v1`).
pub fn lmstudio_openai_config(model_name: &str) -> Result<OpenAIConfig> {
    let api_key = env::var("LM_STUDIO_API_KEY").unwrap_or_else(|_| "lm-studio".to_string());
    let effective_model_name = if model_name.trim().is_empty() {
        DEFAULT_LMSTUDIO_MODEL
    } else {
        model_name
    };
    let base = env::var("LM_STUDIO_OPENAI_BASE_URL")
        .unwrap_or_else(|_| DEFAULT_LMSTUDIO_OPENAI_BASE_URL.to_string());
    Ok(OpenAIConfig::compatible(api_key, base, effective_model_name))
}

#[cfg(test)]
mod tests {
    use super::{qualify_hf_model_id, resolve_provider};

    #[test]
    fn qualify_hf_model_id_uses_username_for_short_model() {
        assert_eq!(
            qualify_hf_model_id("meta-llama", "Llama-3.1-8B-Instruct"),
            "meta-llama/Llama-3.1-8B-Instruct"
        );
    }

    #[test]
    fn qualify_hf_model_id_preserves_qualified_model() {
        assert_eq!(
            qualify_hf_model_id("ignored-user", "google/gemma-2-9b-it"),
            "google/gemma-2-9b-it"
        );
    }

    #[test]
    fn resolve_provider_normalizes_lmstudio_variants() {
        assert_eq!(resolve_provider("lmstudio"), ("openai", true));
        assert_eq!(resolve_provider("lm_studio"), ("openai", true));
        assert_eq!(resolve_provider("lm-studio"), ("openai", true));
        assert_eq!(resolve_provider("LMStudio"), ("openai", true));
    }

    #[test]
    fn resolve_provider_passes_through_standard_providers() {
        assert_eq!(resolve_provider("anthropic"), ("anthropic", false));
        assert_eq!(resolve_provider("openai"), ("openai", false));
        assert_eq!(resolve_provider("gemini"), ("gemini", false));
        assert_eq!(resolve_provider("ollama"), ("ollama", false));
        assert_eq!(
            resolve_provider("hugging-face-inference-provider"),
            ("hugging-face-inference-provider", false)
        );
        assert_eq!(
            resolve_provider("huggingface"),
            ("hugging-face-inference-provider", false)
        );
    }

    #[test]
    fn resolve_provider_returns_unknown_for_unsupported() {
        assert_eq!(resolve_provider("bogus"), ("unknown", false));
    }
}
