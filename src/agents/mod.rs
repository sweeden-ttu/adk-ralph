//! Agent implementations for the Ralph multi-agent autonomous development system.
//!
//! This module provides specialized agents for each phase of the development pipeline:
//! - [`PrdAgent`] - Generates structured requirements from user prompts
//! - [`ArchitectAgent`] - Creates system design and task breakdown from PRD
//! - [`RalphLoopAgent`] - Iteratively implements tasks until completion using
//!   specialist sub-agent roles (Scaffolder, Test Engineer, Documenter,
//!   Assets Manager and Data Analyst, Optimizer, Process Agent)
//! - [`AssetsManagerDataAnalystAgent`] - Maintains auditable external asset/source
//!   records for photos, media, spreadsheets, PDFs, and API links

pub mod agent_embeddings;
pub mod architect_agent;
pub mod assets_manager_agent;
pub mod loop_agent;
pub mod prd_agent;
pub mod resource_aware_agent;
pub mod role_prompts;
pub mod specialist_agents;
pub mod tree_of_thoughts;

pub use agent_embeddings::{
    AgentEmbeddingRecord, AgentEmbeddingSnapshot, AgentEmbeddingStore, AgentIoEvent,
};
pub use architect_agent::ArchitectAgent;
pub use assets_manager_agent::{AssetLibrary, AssetRecord, AssetsManagerDataAnalystAgent};
pub use loop_agent::{CompletionStatus, RalphLoopAgent, RalphLoopAgentBuilder};
pub use prd_agent::{PrdAgent, PrdAgentBuilder, PrdResult};
pub use resource_aware_agent::{PostEventAction, ResourceAwareAgent};
pub use specialist_agents::{SpecialistRunSummary, run_parallel_specialists};
pub use tree_of_thoughts::{TreeOfThoughtsAgent, TreeOfThoughtsAgentBuilder, TreeOfThoughtsConfig};
