//! Agent embedding history store.
//!
//! Persists per-agent input/output history and a fixed-size embedding vector.

use crate::{RalphError, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const EMBEDDING_DIM: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentIoEvent {
    pub timestamp_utc: String,
    pub input: String,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentEmbeddingRecord {
    pub agent: String,
    pub history: Vec<AgentIoEvent>,
    pub embedding: Vec<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentEmbeddingSnapshot {
    pub generated_at_utc: String,
    pub records: BTreeMap<String, AgentEmbeddingRecord>,
}

#[derive(Debug, Clone)]
pub struct AgentEmbeddingStore {
    path: PathBuf,
}

impl AgentEmbeddingStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append_event(
        &self,
        agent: &str,
        input: impl Into<String>,
        output: impl Into<String>,
    ) -> Result<()> {
        let mut snapshot = self.read_or_default()?;
        let record = snapshot
            .records
            .entry(agent.to_string())
            .or_insert_with(|| AgentEmbeddingRecord {
                agent: agent.to_string(),
                history: Vec::new(),
                embedding: vec![0.0; EMBEDDING_DIM],
            });

        record.history.push(AgentIoEvent {
            timestamp_utc: Utc::now().to_rfc3339(),
            input: input.into(),
            output: output.into(),
        });

        let mut corpus = String::new();
        for event in &record.history {
            corpus.push_str("input: ");
            corpus.push_str(&event.input);
            corpus.push('\n');
            corpus.push_str("output: ");
            corpus.push_str(&event.output);
            corpus.push('\n');
        }
        record.embedding = build_embedding_4096(&corpus);

        snapshot.generated_at_utc = Utc::now().to_rfc3339();
        self.write_snapshot(&snapshot)
    }

    fn read_or_default(&self) -> Result<AgentEmbeddingSnapshot> {
        if !self.path.exists() {
            return Ok(AgentEmbeddingSnapshot {
                generated_at_utc: Utc::now().to_rfc3339(),
                records: BTreeMap::new(),
            });
        }
        let content = fs::read_to_string(&self.path).map_err(|e| {
            RalphError::Configuration(format!(
                "Failed to read agent embedding file '{}': {}",
                self.path.display(),
                e
            ))
        })?;
        serde_json::from_str(&content).map_err(|e| {
            RalphError::Configuration(format!(
                "Invalid agent embedding JSON at '{}': {}",
                self.path.display(),
                e
            ))
        })
    }

    fn write_snapshot(&self, snapshot: &AgentEmbeddingSnapshot) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                RalphError::Configuration(format!(
                    "Failed to create embedding directory '{}': {}",
                    parent.display(),
                    e
                ))
            })?;
        }
        let content = serde_json::to_string_pretty(snapshot).map_err(|e| {
            RalphError::Configuration(format!("Failed to serialize embeddings snapshot: {}", e))
        })?;
        fs::write(&self.path, content).map_err(|e| {
            RalphError::Configuration(format!(
                "Failed to write embeddings to '{}': {}",
                self.path.display(),
                e
            ))
        })?;
        Ok(())
    }
}

fn build_embedding_4096(text: &str) -> Vec<f32> {
    let mut vec = vec![0.0f32; EMBEDDING_DIM];
    if text.is_empty() {
        return vec;
    }

    for (i, b) in text.as_bytes().iter().enumerate() {
        let idx = (i.wrapping_mul(131).wrapping_add(*b as usize)) % EMBEDDING_DIM;
        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        vec[idx] += sign * ((*b as f32 / 255.0) + 0.001);
    }

    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in &mut vec {
            *v /= norm;
        }
    }
    vec
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn appends_events_and_keeps_4096_embedding() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("agent_embeddings.json");
        let store = AgentEmbeddingStore::new(&path);

        store
            .append_event("prd_agent", "input prompt", "output prd")
            .expect("append");
        store
            .append_event("prd_agent", "input prompt 2", "output prd 2")
            .expect("append");

        let content = fs::read_to_string(path).expect("read");
        let snapshot: AgentEmbeddingSnapshot = serde_json::from_str(&content).expect("json");
        let rec = snapshot.records.get("prd_agent").expect("record");
        assert_eq!(rec.history.len(), 2);
        assert_eq!(rec.embedding.len(), EMBEDDING_DIM);
    }
}
