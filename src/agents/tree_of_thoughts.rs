//! Tree-of-Thoughts (Lite) implementation.
//!
//! This module provides a lightweight Tree-of-Thoughts (ToT) style solver:
//! - Expand multiple candidate next steps from the current state
//! - Score each candidate with a separate evaluator prompt
//! - Keep the top K (beam search) until max depth or a "final answer" is produced
//!
//! This is intentionally "lite": it reuses a single LLM for both proposing and scoring,
//! favors JSON-only intermediate outputs for robust parsing, and avoids tool use.

use crate::models::ModelConfig;
use crate::{RalphError, Result};
use adk_rust::{Agent, Llm};
use adk_rust::agent::LlmAgentBuilder;
use adk_rust::runner::{Runner, RunnerConfig};
use adk_rust::session::{CreateRequest, InMemorySessionService, SessionService};
use adk_rust::{Content, Part};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::cmp::Ordering;
use std::sync::Arc;

/// Configuration for the Tree-of-Thoughts lite search.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct TreeOfThoughtsConfig {
    /// Maximum search depth (number of expansion rounds).
    pub max_depth: usize,
    /// Number of candidate children to propose per frontier node.
    pub branching_factor: usize,
    /// Beam width: how many nodes to keep after scoring per depth.
    pub beam_width: usize,
    /// If true, stop when a candidate provides a final answer.
    pub stop_on_final: bool,
}

impl Default for TreeOfThoughtsConfig {
    fn default() -> Self {
        Self {
            max_depth: 4,
            branching_factor: 4,
            beam_width: 3,
            stop_on_final: true,
        }
    }
}

/// A single candidate thought produced during expansion.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThoughtCandidate {
    /// A short natural-language next step (no hidden chain-of-thought).
    pub thought: String,
    /// The candidate's proposed next output or intermediate artifact.
    #[serde(default)]
    pub draft: String,
    /// Optional flag that indicates this candidate is a complete answer.
    #[serde(default)]
    pub is_final: bool,
}

/// Score for a candidate.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThoughtScore {
    /// Score from 0 to 10 (higher is better).
    pub score: f32,
    /// One-sentence justification (no chain-of-thought).
    pub reason: String,
}

/// A node in the thought tree.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThoughtNode {
    pub id: String,
    pub parent_id: Option<String>,
    pub depth: usize,
    pub candidate: ThoughtCandidate,
    pub score: Option<ThoughtScore>,
}

/// Final result of a ToT run, including the full explored tree.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TreeOfThoughtsResult {
    /// Best node selected by the search.
    pub best: ThoughtNode,
    /// All nodes explored (including pruned nodes).
    pub nodes: Vec<ThoughtNode>,
}

/// Tree-of-Thoughts (lite) agent. Uses a single LLM to expand and score candidates.
pub struct TreeOfThoughtsAgent {
    model_config: ModelConfig,
    config: TreeOfThoughtsConfig,
    agent: Arc<dyn Agent + Send + Sync>,
}

impl std::fmt::Debug for TreeOfThoughtsAgent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TreeOfThoughtsAgent")
            .field("name", &self.agent.name())
            .field("model_config", &self.model_config)
            .field("config", &self.config)
            .finish()
    }
}

impl TreeOfThoughtsAgent {
    pub fn builder() -> TreeOfThoughtsAgentBuilder {
        TreeOfThoughtsAgentBuilder::default()
    }

    pub fn config(&self) -> TreeOfThoughtsConfig {
        self.config
    }

    pub fn model_config(&self) -> &ModelConfig {
        &self.model_config
    }

    pub fn agent(&self) -> Arc<dyn Agent + Send + Sync> {
        self.agent.clone()
    }

    /// Run a Tree-of-Thoughts search for a user prompt.
    pub async fn solve(&self, prompt: &str) -> Result<TreeOfThoughtsResult> {
        if self.config.max_depth == 0 {
            return Err(RalphError::Configuration(
                "TreeOfThoughtsConfig.max_depth must be > 0".to_string(),
            ));
        }
        if self.config.branching_factor == 0 {
            return Err(RalphError::Configuration(
                "TreeOfThoughtsConfig.branching_factor must be > 0".to_string(),
            ));
        }
        if self.config.beam_width == 0 {
            return Err(RalphError::Configuration(
                "TreeOfThoughtsConfig.beam_width must be > 0".to_string(),
            ));
        }

        // Root node (depth 0) represents the original problem statement.
        let root = ThoughtNode {
            id: new_id(),
            parent_id: None,
            depth: 0,
            candidate: ThoughtCandidate {
                thought: "ROOT".to_string(),
                draft: prompt.to_string(),
                is_final: false,
            },
            score: Some(ThoughtScore {
                score: 0.0,
                reason: "Root node".to_string(),
            }),
        };

        let mut all_nodes: Vec<ThoughtNode> = vec![root.clone()];
        let mut frontier: Vec<ThoughtNode> = vec![root];
        let mut best: Option<ThoughtNode> = None;

        for depth in 1..=self.config.max_depth {
            // Expand each frontier node.
            let mut expanded: Vec<ThoughtNode> = Vec::new();
            for node in &frontier {
                let proposals = self.expand(prompt, node, depth).await?;
                for cand in proposals {
                    expanded.push(ThoughtNode {
                        id: new_id(),
                        parent_id: Some(node.id.clone()),
                        depth,
                        candidate: cand,
                        score: None,
                    });
                }
            }

            // Score expanded nodes.
            for n in &mut expanded {
                let score = self.score(prompt, n).await?;
                n.score = Some(score);
            }

            // Persist explored nodes.
            all_nodes.extend(expanded.clone());

            // Optionally stop early on a strong final answer.
            if self.config.stop_on_final {
                if let Some(final_best) = expanded
                    .iter()
                    .filter(|n| n.candidate.is_final)
                    .max_by(|a, b| cmp_score(a, b))
                    .cloned()
                {
                    best = Some(final_best);
                    break;
                }
            }

            // Select next frontier via beam search.
            expanded.sort_by(|a, b| cmp_score(b, a)); // descending
            frontier = expanded
                .into_iter()
                .take(self.config.beam_width)
                .collect();

            // Track best-so-far.
            if let Some(candidate_best) = frontier.first().cloned() {
                best = match best.take() {
                    None => Some(candidate_best),
                    Some(prev) => Some(if cmp_score(&candidate_best, &prev) == Ordering::Greater {
                        candidate_best
                    } else {
                        prev
                    }),
                };
            }
        }

        let best = best.ok_or_else(|| {
            RalphError::Agent {
                agent: "tree-of-thoughts".to_string(),
                message: "Tree-of-thoughts search produced no candidates".to_string(),
            }
        })?;

        Ok(TreeOfThoughtsResult { best, nodes: all_nodes })
    }

    async fn expand(
        &self,
        original_prompt: &str,
        node: &ThoughtNode,
        depth: usize,
    ) -> Result<Vec<ThoughtCandidate>> {
        let schema = json!({
            "type": "array",
            "minItems": 1,
            "items": {
                "type": "object",
                "properties": {
                    "thought": { "type": "string" },
                    "draft": { "type": "string" },
                    "is_final": { "type": "boolean" }
                },
                "required": ["thought", "draft", "is_final"]
            }
        });

        let instruction = r#"You are a Tree-of-Thoughts proposer.

Return ONLY valid JSON (no markdown fences). Do not reveal chain-of-thought.
Produce concise candidate next steps and a short draft output for each candidate.

Rules:
- Output MUST be a JSON array of objects: { "thought": string, "draft": string, "is_final": boolean }.
- "thought" should be a short next step description (1 sentence).
- "draft" should be the proposed next output (can be partial).
- Set "is_final": true only if the "draft" is a complete final answer.
"#;

        let user = format!(
            "Original problem:\n{original_prompt}\n\nCurrent node depth: {depth}\nCurrent state/draft:\n{}\n\nPropose exactly {} candidates.",
            node.candidate.draft,
            self.config.branching_factor
        );

        let text = self.run_once(instruction, Some(schema), &user).await?;
        let mut cands: Vec<ThoughtCandidate> = parse_json(&text).map_err(|e| {
            RalphError::Agent {
                agent: "tree-of-thoughts".to_string(),
                message: format!("Failed to parse ToT expansion JSON: {}", e),
            }
        })?;

        // Best effort: enforce branching_factor.
        if cands.len() > self.config.branching_factor {
            cands.truncate(self.config.branching_factor);
        }
        if cands.is_empty() {
            return Err(RalphError::Agent {
                agent: "tree-of-thoughts".to_string(),
                message: "ToT expansion returned empty candidate list".to_string(),
            });
        }
        Ok(cands)
    }

    async fn score(&self, original_prompt: &str, node: &ThoughtNode) -> Result<ThoughtScore> {
        let schema = json!({
            "type": "object",
            "properties": {
                "score": { "type": "number" },
                "reason": { "type": "string" }
            },
            "required": ["score", "reason"]
        });

        let instruction = r#"You are a Tree-of-Thoughts evaluator.

Return ONLY valid JSON (no markdown fences). Do not reveal chain-of-thought.
Score the candidate on correctness and progress toward solving the problem.

Rules:
- Output MUST be JSON object: { "score": number, "reason": string }.
- score range: 0.0 to 10.0 (higher is better)
- reason: 1 short sentence (no hidden reasoning)
"#;

        let user = format!(
            "Original problem:\n{original_prompt}\n\nCandidate thought:\n{}\n\nCandidate draft:\n{}\n\nProvide a numeric score and short reason.",
            node.candidate.thought, node.candidate.draft
        );

        let text = self.run_once(instruction, Some(schema), &user).await?;
        let mut s: ThoughtScore = parse_json(&text).map_err(|e| RalphError::Agent {
            agent: "tree-of-thoughts".to_string(),
            message: format!("Failed to parse ToT score JSON: {}", e),
        })?;

        // Clamp to expected range.
        if !s.score.is_finite() {
            s.score = 0.0;
        }
        if s.score < 0.0 {
            s.score = 0.0;
        }
        if s.score > 10.0 {
            s.score = 10.0;
        }
        Ok(s)
    }

    async fn run_once(
        &self,
        instruction: &str,
        output_schema: Option<serde_json::Value>,
        user_text: &str,
    ) -> Result<String> {
        let mut builder = LlmAgentBuilder::new("tree-of-thoughts")
            .description("Tree-of-Thoughts lite proposer/evaluator")
            .model(create_model_from_config(&self.model_config).await?)
            .instruction(instruction);

        if let Some(schema) = output_schema {
            builder = builder.output_schema(schema);
        }

        let agent = builder.build().map_err(|e| RalphError::Agent {
            agent: "tree-of-thoughts".to_string(),
            message: e.to_string(),
        })?;

        let session_service: Arc<dyn SessionService> = Arc::new(InMemorySessionService::new());
        let session_id = format!("tot-{}", uuid::Uuid::new_v4());
        session_service
            .create(CreateRequest {
                app_name: "ralph-tot".to_string(),
                user_id: "tree-of-thoughts".to_string(),
                session_id: Some(session_id.clone()),
                state: std::collections::HashMap::new(),
            })
            .await
            .map_err(|e| RalphError::Agent {
                agent: "tree-of-thoughts".to_string(),
                message: format!("Failed to create session: {}", e),
            })?;

        let runner = Runner::new(RunnerConfig {
            app_name: "ralph-tot".to_string(),
            agent: Arc::new(agent),
            session_service,
            artifact_service: None,
            memory_service: None,
            plugin_manager: None,
            compaction_config: None,
            run_config: None,
        })
        .map_err(|e| RalphError::Agent {
            agent: "tree-of-thoughts".to_string(),
            message: format!("Failed to create runner: {}", e),
        })?;

        let user_content = Content {
            role: "user".to_string(),
            parts: vec![Part::Text {
                text: user_text.to_string(),
            }],
        };

        let mut stream = runner
            .run("tree-of-thoughts".to_string(), session_id, user_content)
            .await
            .map_err(|e| RalphError::Agent {
                agent: "tree-of-thoughts".to_string(),
                message: e.to_string(),
            })?;

        use futures::StreamExt;
        let mut response_text = String::new();
        while let Some(result) = stream.next().await {
            let event = result.map_err(|e| RalphError::Agent {
                agent: "tree-of-thoughts".to_string(),
                message: e.to_string(),
            })?;
            if let Some(content) = &event.llm_response.content {
                for part in &content.parts {
                    if let Part::Text { text } = part {
                        response_text.push_str(text);
                    }
                }
            }
        }
        Ok(response_text)
    }
}

/// Builder for [`TreeOfThoughtsAgent`].
pub struct TreeOfThoughtsAgentBuilder {
    model: Option<Arc<dyn Llm>>,
    model_config: ModelConfig,
    config: TreeOfThoughtsConfig,
}

impl Default for TreeOfThoughtsAgentBuilder {
    fn default() -> Self {
        Self {
            model: None,
            model_config: ModelConfig::default(),
            config: TreeOfThoughtsConfig::default(),
        }
    }
}

impl TreeOfThoughtsAgentBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn model(mut self, model: Arc<dyn Llm>) -> Self {
        self.model = Some(model);
        self
    }

    pub fn model_config(mut self, config: ModelConfig) -> Self {
        self.model_config = config;
        self
    }

    pub fn config(mut self, config: TreeOfThoughtsConfig) -> Self {
        self.config = config;
        self
    }

    pub async fn build(self) -> Result<TreeOfThoughtsAgent> {
        let model = match self.model {
            Some(m) => m,
            None => create_model_from_config(&self.model_config).await?,
        };

        // A minimal agent instance; we create per-call proposer/evaluator agents in `run_once`.
        let agent = LlmAgentBuilder::new("tree-of-thoughts")
            .description("Tree-of-Thoughts lite agent placeholder")
            .model(model)
            .instruction("Tree-of-Thoughts lite agent")
            .build()
            .map_err(|e| RalphError::Agent {
                agent: "tree-of-thoughts".to_string(),
                message: e.to_string(),
            })?;

        Ok(TreeOfThoughtsAgent {
            model_config: self.model_config,
            config: self.config,
            agent: Arc::new(agent),
        })
    }
}

async fn create_model_from_config(config: &ModelConfig) -> Result<Arc<dyn Llm>> {
    crate::models::create_llm_from_config(config).await
}

fn parse_json<T: for<'de> Deserialize<'de>>(text: &str) -> std::result::Result<T, serde_json::Error> {
    let trimmed = text.trim();
    if let Ok(v) = serde_json::from_str::<T>(trimmed) {
        return Ok(v);
    }

    // Handle accidental fenced output even though we disallow it.
    let unfenced = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .map(str::trim)
        .and_then(|s| s.strip_suffix("```"))
        .map(str::trim);

    if let Some(candidate) = unfenced {
        if let Ok(v) = serde_json::from_str::<T>(candidate) {
            return Ok(v);
        }
    }

    // Best effort: extract outermost JSON block.
    if let (Some(start_arr), Some(end_arr)) = (trimmed.find('['), trimmed.rfind(']')) {
        if start_arr < end_arr {
            if let Ok(v) = serde_json::from_str::<T>(&trimmed[start_arr..=end_arr]) {
                return Ok(v);
            }
        }
    }
    if let (Some(start_obj), Some(end_obj)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if start_obj < end_obj {
            if let Ok(v) = serde_json::from_str::<T>(&trimmed[start_obj..=end_obj]) {
                return Ok(v);
            }
        }
    }

    serde_json::from_str::<T>(trimmed)
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn cmp_score(a: &ThoughtNode, b: &ThoughtNode) -> Ordering {
    let sa = a.score.as_ref().map(|s| s.score).unwrap_or(f32::NEG_INFINITY);
    let sb = b.score.as_ref().map(|s| s.score).unwrap_or(f32::NEG_INFINITY);
    sa.partial_cmp(&sb).unwrap_or(Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_json_fenced_ok() {
        let text = r#"```json
{"score": 7.5, "reason": "Looks good."}
```"#;
        let s: ThoughtScore = parse_json(text).unwrap();
        assert_eq!(s.score, 7.5);
        assert_eq!(s.reason, "Looks good.");
    }

    #[test]
    fn test_cmp_score_orders() {
        let a = ThoughtNode {
            id: "a".to_string(),
            parent_id: None,
            depth: 1,
            candidate: ThoughtCandidate {
                thought: "t".to_string(),
                draft: "d".to_string(),
                is_final: false,
            },
            score: Some(ThoughtScore {
                score: 9.0,
                reason: "x".to_string(),
            }),
        };
        let b = ThoughtNode {
            score: Some(ThoughtScore {
                score: 2.0,
                reason: "y".to_string(),
            }),
            ..a.clone()
        };
        assert_eq!(cmp_score(&a, &b), Ordering::Greater);
    }
}