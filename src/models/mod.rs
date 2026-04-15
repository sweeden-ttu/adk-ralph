//! Data models for Ralph multi-agent autonomous development system.
//!
//! This module contains:
//! - PRD data structures for requirements management
//! - Design document structures for architecture
//! - Task list structures for implementation planning
//! - Progress log structures for tracking learnings
//! - Configuration management for multi-agent support

pub mod config;
pub mod design;
pub mod openai_helper;
pub mod prd;
pub mod progress;
pub mod tasks;

// Re-export public API
pub use config::{
    AgentModelConfig, DebugLevel, DEFAULT_HF_MODEL, DEFAULT_HF_OPENAI_BASE_URL,
    DEFAULT_LMSTUDIO_MODEL, DEFAULT_LMSTUDIO_OPENAI_BASE_URL, DEFAULT_OLLAMA_HOST,
    DEFAULT_OLLAMA_MODEL, MAX_ITERATIONS_LIMIT, MAX_RETRIES_LIMIT, MAX_TOKENS_LIMIT, ModelConfig,
    RalphConfig, RalphConfigBuilder, ResourceGovernanceConfig, SUPPORTED_PROVIDERS, TelemetryConfig,
    ValidationError,
};
pub use design::{Component, DesignDocument, FileStructure, TechnologyStack};
pub use openai_helper::{
    create_llm_from_config, hugging_face_inference_openai_config_for_model, is_gemma_3_4b_model,
    lmstudio_openai_config, openai_config_for_model, qualify_hf_model_id, resolve_provider,
};
pub use prd::{AcceptanceCriterion, PrdDocument, PrdStats, UserStory};
pub use progress::{ProgressEntry, ProgressLog, ProgressSummary, TestResults};
pub use tasks::{Phase, Sprint, Task, TaskComplexity, TaskList, TaskStatus};
