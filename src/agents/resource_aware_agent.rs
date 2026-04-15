//! Resource-aware governor for token budgets, throttling, and error backoff.
//!
//! This is not an LLM `Agent` in the ADK sense; it observes runner events and errors
//! and applies **actions**: cumulative token accounting, soft-limit throttling (a form
//! of “agent rotation” / load shedding before hard exhaustion), and exponential
//! backoff on stream failures.

use crate::RalphError;
use crate::models::ResourceGovernanceConfig;
use adk_rust::UsageMetadata;
use std::time::Duration;
use tracing::{info, warn};

/// Actions the governor requests after processing an LLM response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostEventAction {
    /// Continue immediately.
    None,
    /// Pause before processing further events (natural throttle).
    Throttle(Duration),
    /// Stop the run — hard token budget exceeded.
    Stop { reason: String },
}

/// Tracks session usage and applies resource policy.
#[derive(Debug, Clone)]
pub struct ResourceAwareAgent {
    cfg: ResourceGovernanceConfig,
    session_tokens: u64,
    consecutive_errors: u32,
    /// Escalation tier after crossing soft budget (capped by config).
    rotation_tier: u8,
    soft_threshold_crossed: bool,
}

impl ResourceAwareAgent {
    /// Build a governor when enabled in config; otherwise `None`.
    pub fn maybe_new(cfg: &ResourceGovernanceConfig) -> Option<Self> {
        if !cfg.enabled {
            return None;
        }
        Some(Self {
            cfg: cfg.clone(),
            session_tokens: 0,
            consecutive_errors: 0,
            rotation_tier: 0,
            soft_threshold_crossed: false,
        })
    }

    /// Reset error streak after a successful runner event.
    pub fn record_successful_event(&mut self) {
        self.consecutive_errors = 0;
    }

    /// Accumulate tokens from provider usage metadata and evaluate limits.
    pub fn accumulate_and_evaluate(&mut self, usage: Option<&UsageMetadata>) -> PostEventAction {
        if let Some(u) = usage {
            let delta = token_delta(u);
            if delta > 0 {
                self.session_tokens = self.session_tokens.saturating_add(delta);
                info!(
                    session_tokens = self.session_tokens,
                    delta, "resource governor: recorded LLM usage"
                );
            }
        }

        if let Some(budget) = self.cfg.session_token_budget {
            if self.session_tokens >= budget {
                return PostEventAction::Stop {
                    reason: format!(
                        "Session token budget exhausted: {} >= {} total tokens (configure RALPH_SESSION_TOKEN_BUDGET or disable RALPH_RESOURCE_GOVERNANCE).",
                        self.session_tokens, budget
                    ),
                };
            }

            let soft_limit = soft_limit_tokens(budget, self.cfg.soft_budget_ratio);
            if soft_limit > 0 && self.session_tokens >= soft_limit && !self.soft_threshold_crossed {
                self.soft_threshold_crossed = true;
                self.rotation_tier = self
                    .rotation_tier
                    .saturating_add(1)
                    .min(self.cfg.agent_rotation_steps.max(1));
                let sleep_ms = self
                    .cfg
                    .soft_throttle_sleep_ms
                    .saturating_mul(1u64 << (self.rotation_tier.saturating_sub(1)).min(4));
                warn!(
                    session_tokens = self.session_tokens,
                    soft_limit,
                    rotation_tier = self.rotation_tier,
                    sleep_ms,
                    "resource governor: soft token threshold reached — throttling (rotation tier {})",
                    self.rotation_tier
                );
                return PostEventAction::Throttle(Duration::from_millis(sleep_ms.max(1)));
            }
        }

        PostEventAction::None
    }

    /// Called for every runner stream error: log, backoff, detect token/rate pressure.
    pub fn on_stream_error(&mut self, message: &str) -> Duration {
        self.on_error_inner("ralph-loop stream", message)
    }

    /// Called when a pipeline phase (PRD, design, implementation) returns an error.
    pub fn on_pipeline_error(&mut self, phase: &str, err: &RalphError) -> Duration {
        self.on_error_inner(phase, &err.to_string())
    }

    fn on_error_inner(&mut self, source: &str, message: &str) -> Duration {
        self.consecutive_errors = self.consecutive_errors.saturating_add(1);
        let pressure = looks_like_token_or_rate_limit(message);
        warn!(
            source,
            consecutive_errors = self.consecutive_errors,
            pressure,
            "resource governor: error observed"
        );

        let mut backoff_ms = exponential_backoff_ms(
            self.cfg.error_backoff_base_ms,
            self.consecutive_errors,
            self.cfg.error_backoff_max_ms,
        );

        if pressure {
            backoff_ms = backoff_ms
                .saturating_mul(2)
                .min(self.cfg.error_backoff_max_ms);
            info!(
                backoff_ms,
                "resource governor: token/rate-limit signal — extended backoff"
            );
        }

        Duration::from_millis(backoff_ms.max(1))
    }

    /// Cumulative session tokens observed (for tests and telemetry).
    pub fn session_tokens(&self) -> u64 {
        self.session_tokens
    }

    /// Current rotation tier after soft-limit crossings.
    pub fn rotation_tier(&self) -> u8 {
        self.rotation_tier
    }
}

fn token_delta(u: &UsageMetadata) -> u64 {
    let total = u.total_token_count.max(0) as u64;
    if total > 0 {
        return total;
    }
    let p = u.prompt_token_count.max(0) as u64;
    let c = u.candidates_token_count.max(0) as u64;
    p.saturating_add(c)
}

fn soft_limit_tokens(budget: u64, ratio: f32) -> u64 {
    if !(ratio.is_finite()) || ratio <= 0.0 {
        return 0;
    }
    let r = f64::from(ratio).clamp(0.0, 1.0);
    ((budget as f64) * r).floor() as u64
}

fn exponential_backoff_ms(base: u64, consecutive: u32, max_ms: u64) -> u64 {
    let shift = consecutive.saturating_sub(1).min(12);
    base.saturating_mul(1u64 << shift).min(max_ms)
}

fn looks_like_token_or_rate_limit(message: &str) -> bool {
    let m = message.to_lowercase();
    m.contains("rate limit")
        || m.contains("ratelimit")
        || m.contains("429")
        || m.contains("too many requests")
        || m.contains("token")
            && (m.contains("limit") || m.contains("exceeded") || m.contains("context length"))
        || m.contains("maximum context")
        || m.contains("max_tokens")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_delta_prefers_total() {
        let u = UsageMetadata {
            prompt_token_count: 10,
            candidates_token_count: 20,
            total_token_count: 100,
        };
        assert_eq!(token_delta(&u), 100);
    }

    #[test]
    fn token_delta_falls_back_to_sum() {
        let u = UsageMetadata {
            prompt_token_count: 10,
            candidates_token_count: 20,
            total_token_count: 0,
        };
        assert_eq!(token_delta(&u), 30);
    }

    #[test]
    fn hard_stop_when_budget_reached() {
        let cfg = ResourceGovernanceConfig {
            enabled: true,
            session_token_budget: Some(100),
            soft_budget_ratio: 0.5,
            ..Default::default()
        };
        let mut g = ResourceAwareAgent::maybe_new(&cfg).unwrap();
        let u = UsageMetadata {
            prompt_token_count: 0,
            candidates_token_count: 0,
            total_token_count: 100,
        };
        let a = g.accumulate_and_evaluate(Some(&u));
        assert!(matches!(a, PostEventAction::Stop { .. }));
    }

    #[test]
    fn soft_threshold_triggers_throttle_once() {
        let cfg = ResourceGovernanceConfig {
            enabled: true,
            session_token_budget: Some(1000),
            soft_budget_ratio: 0.8,
            soft_throttle_sleep_ms: 10,
            agent_rotation_steps: 3,
            ..Default::default()
        };
        let mut g = ResourceAwareAgent::maybe_new(&cfg).unwrap();
        // 799 < soft (800)
        let u1 = UsageMetadata {
            prompt_token_count: 0,
            candidates_token_count: 0,
            total_token_count: 799,
        };
        assert_eq!(g.accumulate_and_evaluate(Some(&u1)), PostEventAction::None);
        // cross soft
        let u2 = UsageMetadata {
            prompt_token_count: 0,
            candidates_token_count: 0,
            total_token_count: 2,
        };
        let a = g.accumulate_and_evaluate(Some(&u2));
        assert!(matches!(a, PostEventAction::Throttle(_)));
        assert_eq!(g.rotation_tier(), 1);
        // further events do not re-fire soft (same session)
        let a2 = g.accumulate_and_evaluate(Some(&u2));
        assert_eq!(a2, PostEventAction::None);
    }

    #[test]
    fn stream_error_backoff_increases() {
        let cfg = ResourceGovernanceConfig {
            enabled: true,
            error_backoff_base_ms: 1,
            error_backoff_max_ms: 1000,
            ..Default::default()
        };
        let mut g = ResourceAwareAgent::maybe_new(&cfg).unwrap();
        let d1 = g.on_stream_error("network glitch");
        let d2 = g.on_stream_error("network glitch");
        assert!(d2 >= d1);
    }
}
