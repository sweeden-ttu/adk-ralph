//! Assets Manager and Data Analyst agent utilities.
//!
//! This module maintains a structured source library for external assets and APIs.

use crate::agents::role_prompts::assets_manager_data_analyst::ASSETS_MANAGER_DATA_ANALYST_PROMPT;
use crate::{RalphError, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// A single discovered external asset entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetRecord {
    pub id: String,
    pub title: String,
    pub source_url: String,
    pub asset_type: String,
    pub discovered_at_utc: String,
    pub relevance: String,
    pub used_in_paths: Vec<String>,
    pub notes: String,
}

/// Source library persisted under `ll/_data`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetLibrary {
    pub generated_by: String,
    pub generated_at_utc: String,
    pub records: Vec<AssetRecord>,
}

impl Default for AssetLibrary {
    fn default() -> Self {
        Self {
            generated_by: "Assets Manager and Data Analyst Agent".to_string(),
            generated_at_utc: Utc::now().to_rfc3339(),
            records: Vec::new(),
        }
    }
}

/// Lightweight utility agent for managing project asset/source metadata.
#[derive(Debug, Clone)]
pub struct AssetsManagerDataAnalystAgent {
    library_path: PathBuf,
    prompt_output_path: PathBuf,
}

impl AssetsManagerDataAnalystAgent {
    pub fn new(library_path: impl Into<PathBuf>) -> Self {
        let prompt_output_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/prompts/library-go.md");
        Self {
            library_path: library_path.into(),
            prompt_output_path,
        }
    }

    pub fn with_prompt_output_path(mut self, prompt_output_path: impl Into<PathBuf>) -> Self {
        self.prompt_output_path = prompt_output_path.into();
        self
    }

    pub fn library_path(&self) -> &Path {
        &self.library_path
    }

    /// Ensure the asset library exists and has valid JSON.
    pub fn ensure_library(&self) -> Result<()> {
        if let Some(parent) = self.library_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                RalphError::Configuration(format!(
                    "Failed to create asset library directory '{}': {}",
                    parent.display(),
                    e
                ))
            })?;
        }

        if !self.library_path.exists() {
            let initial = AssetLibrary::default();
            self.write_library(&initial)?;
        }

        Ok(())
    }

    /// Create starter records from a prompt to seed discovery work.
    pub fn seed_from_prompt(&self, prompt: &str) -> Result<()> {
        let mut library = self.read_library()?;
        let now = Utc::now().to_rfc3339();
        let mut existing_keys = library
            .records
            .iter()
            .map(|r| format!("{}|{}", r.title, r.source_url))
            .collect::<HashSet<_>>();
        let keywords = prompt
            .split_whitespace()
            .map(|w| {
                w.trim_matches(|c: char| !c.is_alphanumeric())
                    .to_lowercase()
            })
            .filter(|w| w.len() > 4)
            .take(6)
            .collect::<Vec<_>>();

        for keyword in keywords {
            let record = AssetRecord {
                id: Uuid::new_v4().to_string(),
                title: format!("Discovery queue: {}", keyword),
                source_url: format!("https://www.google.com/search?q={}", keyword),
                asset_type: "search-seed".to_string(),
                discovered_at_utc: now.clone(),
                relevance: "candidate".to_string(),
                used_in_paths: vec![],
                notes: "Seed query for continual web discovery (photos/media/sheets/pdfs/apis)."
                    .to_string(),
            };
            self.insert_if_new(&mut library.records, &mut existing_keys, record);
        }

        let mut snapshot_rows = Vec::new();
        if let Some(ll_root) = self.infer_ll_root() {
            self.ingest_candidates_into_library(
                &ll_root,
                &now,
                &mut library.records,
                &mut existing_keys,
                &mut snapshot_rows,
            )?;
        }

        library.generated_at_utc = now;
        self.write_library(&library)?;
        self.sync_library_prompt(prompt, &snapshot_rows)
    }

    fn infer_ll_root(&self) -> Option<PathBuf> {
        let mut current = self.library_path.parent()?;
        while let Some(parent) = current.parent() {
            if current.file_name().and_then(|n| n.to_str()) == Some("_data") {
                let ll_root = parent.to_path_buf();
                if ll_root.join("_data").exists() && ll_root.join("_candidates").exists() {
                    return Some(ll_root);
                }
            }
            current = parent;
        }
        None
    }

    fn ingest_candidates_into_library(
        &self,
        ll_root: &Path,
        now: &str,
        records: &mut Vec<AssetRecord>,
        existing_keys: &mut HashSet<String>,
        snapshot_rows: &mut Vec<String>,
    ) -> Result<()> {
        let yaml_paths = [
            ll_root.join("_data/candidates.yml"),
            ll_root.join("_candidates/candidates.yml"),
        ];

        for yaml_path in yaml_paths {
            if !yaml_path.exists() {
                continue;
            }
            let content = fs::read_to_string(&yaml_path).map_err(|e| {
                RalphError::Configuration(format!(
                    "Failed to read candidate data '{}': {}",
                    yaml_path.display(),
                    e
                ))
            })?;
            let parsed: Value = serde_yaml::from_str(&content).map_err(|e| {
                RalphError::Configuration(format!(
                    "Invalid YAML in candidate data '{}': {}",
                    yaml_path.display(),
                    e
                ))
            })?;

            let entries = candidate_entries(&parsed);
            for entry in entries {
                let name = get_yaml_str(&entry, &["name", "candidate_name"]).unwrap_or("Unknown");
                let office = get_yaml_str(&entry, &["position", "office", "race"])
                    .unwrap_or("Unknown Office");
                let status = get_yaml_str(&entry, &["status"]).unwrap_or("unknown");
                let incumbent = get_yaml_str(&entry, &["office_incumbent_name"]).unwrap_or("n/a");
                let headshot =
                    get_yaml_str(&entry, &["headshot_url", "image", "photo_url"]).unwrap_or("n/a");

                let title = format!("Candidate record: {} ({})", name, office);
                let source_url = format!("https://legalluminary.com/candidates/?office={}", office);
                let notes = format!(
                    "Published candidate dataset entry from '{}'; status={}, incumbent={}, headshot_url={}",
                    yaml_path.display(),
                    status,
                    incumbent,
                    headshot
                );
                let used_in_paths = vec![yaml_path.display().to_string()];
                let record = AssetRecord {
                    id: Uuid::new_v4().to_string(),
                    title: title.clone(),
                    source_url,
                    asset_type: "published-candidate-data".to_string(),
                    discovered_at_utc: now.to_string(),
                    relevance: "high".to_string(),
                    used_in_paths,
                    notes,
                };
                self.insert_if_new(records, existing_keys, record);
                snapshot_rows.push(format!(
                    "- `{}` | `{}` | status=`{}` | incumbent=`{}`",
                    name, office, status, incumbent
                ));
            }
        }

        Ok(())
    }

    fn insert_if_new(
        &self,
        records: &mut Vec<AssetRecord>,
        existing_keys: &mut HashSet<String>,
        record: AssetRecord,
    ) {
        let key = format!("{}|{}", record.title, record.source_url);
        if existing_keys.insert(key) {
            records.push(record);
        }
    }

    fn sync_library_prompt(&self, seed_prompt: &str, snapshot_rows: &[String]) -> Result<()> {
        if let Some(parent) = self.prompt_output_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                RalphError::Configuration(format!(
                    "Failed to create prompt output directory '{}': {}",
                    parent.display(),
                    e
                ))
            })?;
        }

        let now = Utc::now().to_rfc3339();
        let mut snapshot = snapshot_rows.to_vec();
        snapshot.sort();
        snapshot.dedup();
        if snapshot.len() > 40 {
            snapshot.truncate(40);
        }
        let snapshot_block = if snapshot.is_empty() {
            "- No published candidate rows were discovered from `ll/_data` or `ll/_candidates`."
                .to_string()
        } else {
            snapshot.join("\n")
        };

        let content = format!(
            "# Legal Luminary Library Sync Prompt\n\n\
This prompt is auto-generated by Ralph's `AssetsManagerDataAnalystAgent`.\n\
It is synchronized with published Legal Luminary candidate data and the active role prompt contract.\n\n\
## Source of Truth\n\n\
- `ll/_data`\n\
- `ll/_candidates`\n\
- Published site target: `https://legalluminary.com`\n\
- Last synced (UTC): `{now}`\n\n\
## Role Prompt Contract\n\n\
```text\n{ASSETS_MANAGER_DATA_ANALYST_PROMPT}\n```\n\n\
## Seed Prompt\n\n\
{seed_prompt}\n\n\
## Published Candidate Snapshot\n\n\
{snapshot_block}\n"
        );

        fs::write(&self.prompt_output_path, content).map_err(|e| {
            RalphError::Configuration(format!(
                "Failed to write synced library prompt '{}': {}",
                self.prompt_output_path.display(),
                e
            ))
        })?;

        Ok(())
    }

    fn read_library(&self) -> Result<AssetLibrary> {
        let content = fs::read_to_string(&self.library_path).map_err(|e| {
            RalphError::Configuration(format!(
                "Failed to read asset library '{}': {}",
                self.library_path.display(),
                e
            ))
        })?;
        serde_json::from_str(&content).map_err(|e| {
            RalphError::Configuration(format!(
                "Asset library JSON is invalid at '{}': {}",
                self.library_path.display(),
                e
            ))
        })
    }

    fn write_library(&self, library: &AssetLibrary) -> Result<()> {
        let content = serde_json::to_string_pretty(library).map_err(|e| {
            RalphError::Configuration(format!("Failed to serialize asset library: {}", e))
        })?;
        fs::write(&self.library_path, content).map_err(|e| {
            RalphError::Configuration(format!(
                "Failed to write asset library '{}': {}",
                self.library_path.display(),
                e
            ))
        })?;
        Ok(())
    }
}

fn get_yaml_str<'a>(entry: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(v) = entry.get(key)
            && let Some(s) = v.as_str()
        {
            return Some(s);
        }
    }
    None
}

fn candidate_entries(parsed: &Value) -> Vec<Value> {
    if let Some(seq) = parsed.as_sequence() {
        return seq.clone();
    }
    parsed
        .as_mapping()
        .and_then(|m| m.get(Value::String("candidates".to_string())))
        .and_then(Value::as_sequence)
        .cloned()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn seeds_library_from_ll_candidate_data_and_syncs_prompt() {
        let tmp = tempdir().expect("tmpdir");
        let ll_root = tmp.path().join("ll");
        let data_dir = ll_root.join("_data");
        let candidates_dir = ll_root.join("_candidates");
        fs::create_dir_all(&data_dir).expect("create _data");
        fs::create_dir_all(&candidates_dir).expect("create _candidates");

        fs::write(
            data_dir.join("candidates.yml"),
            r#"
metadata:
  last_updated: "2026-03-25"
candidates:
  - name: Judge Gregory Johnson
    position: Bell JP P4 Place 1
    status: incumbent
    office_incumbent_name: Gregory Johnson
    headshot_url: https://example.com/johnson.jpg
"#,
        )
        .expect("write data candidates");

        fs::write(
            candidates_dir.join("candidates.yml"),
            r#"
- name: Nicola J. James
  position: Bell JP P4 Place 2
  status: incumbent
  office_incumbent_name: Nicola J. James
  headshot_url: https://example.com/james.jpg
"#,
        )
        .expect("write candidates");

        let library_path = data_dir.join("asset_library.json");
        let prompt_path = tmp.path().join("library-go.md");
        let agent =
            AssetsManagerDataAnalystAgent::new(&library_path).with_prompt_output_path(&prompt_path);

        agent.ensure_library().expect("ensure library");
        agent
            .seed_from_prompt("sync legal luminary candidate records")
            .expect("seed");

        let library_content = fs::read_to_string(&library_path).expect("read library");
        assert!(library_content.contains("Judge Gregory Johnson"));
        assert!(library_content.contains("Nicola J. James"));
        assert!(library_content.contains("published-candidate-data"));

        let prompt_content = fs::read_to_string(&prompt_path).expect("read prompt output");
        assert!(prompt_content.contains("Published Candidate Snapshot"));
        assert!(prompt_content.contains("Bell JP P4 Place 1"));
        assert!(prompt_content.contains("Bell JP P4 Place 2"));
    }
}
