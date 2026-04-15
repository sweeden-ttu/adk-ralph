use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::models::{FilingCandidate, ReconciliationReport, ReconciliationSummary, Snapshot};
use crate::semantics::now_utc_rfc3339;

pub fn reconcile(snapshot_path: &Path, dossiers_dir: &Path) -> Result<ReconciliationReport> {
    let raw = fs::read_to_string(snapshot_path)
        .with_context(|| format!("failed to read snapshot: {}", snapshot_path.display()))?;
    let snapshot: Snapshot = serde_json::from_str(&raw)
        .with_context(|| format!("invalid snapshot json: {}", snapshot_path.display()))?;

    let filing_candidates = extract_filing_candidates(&snapshot);
    let filing_map: BTreeMap<String, FilingCandidate> = filing_candidates
        .into_iter()
        .map(|c| (c.slug.clone(), c))
        .collect();
    let filing_slugs: BTreeSet<String> = filing_map.keys().cloned().collect();
    let dossier_slugs = collect_dossier_slugs(dossiers_dir)?;

    let matched_slugs: Vec<String> = filing_slugs.intersection(&dossier_slugs).cloned().collect();
    let filings_only_slugs: Vec<String> = filing_slugs.difference(&dossier_slugs).cloned().collect();
    let dossiers_only_slugs: Vec<String> = dossier_slugs.difference(&filing_slugs).cloned().collect();

    let matched: Vec<FilingCandidate> = matched_slugs
        .iter()
        .filter_map(|s| filing_map.get(s).cloned())
        .collect();
    let filings_only: Vec<FilingCandidate> = filings_only_slugs
        .iter()
        .filter_map(|s| filing_map.get(s).cloned())
        .collect();

    Ok(ReconciliationReport {
        generated_at: now_utc_rfc3339(),
        snapshot_path: snapshot_path.display().to_string(),
        dossiers_dir: dossiers_dir.display().to_string(),
        summary: ReconciliationSummary {
            filing_candidates: filing_slugs.len(),
            dossier_folders: dossier_slugs.len(),
            matched: matched.len(),
            filings_only: filings_only.len(),
            dossiers_only: dossiers_only_slugs.len(),
        },
        matched,
        filings_only,
        dossiers_only: dossiers_only_slugs,
    })
}

fn extract_filing_candidates(snapshot: &Snapshot) -> Vec<FilingCandidate> {
    let mut out: BTreeMap<String, FilingCandidate> = BTreeMap::new();
    for c in &snapshot.candidates {
        let e = c.first_seen_election.to_lowercase();
        if !e.contains("2026") {
            continue;
        }
        if !e.contains("election") && !e.contains("district") {
            continue;
        }
        out.insert(c.slug.clone(), c.clone());
    }
    out.into_values().collect()
}

fn collect_dossier_slugs(dir: &Path) -> Result<BTreeSet<String>> {
    let mut slugs = BTreeSet::new();
    if !dir.is_dir() {
        return Ok(slugs);
    }
    for entry in fs::read_dir(dir).with_context(|| format!("read_dir failed: {}", dir.display()))? {
        let entry = entry?;
        let path: PathBuf = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|v| v.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        slugs.insert(name.to_owned());
    }
    Ok(slugs)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::reconcile;

    #[test]
    fn reconcile_reports_expected_mismatches() {
        let td = TempDir::new().expect("tempdir");
        let root = td.path();
        let snapshot_path = root.join("latest_snapshot.json");
        let dossiers_dir = root.join("municipal");
        fs::create_dir_all(&dossiers_dir).expect("mkdir");

        let snapshot = r#"{
          "candidates": [
            {
              "name": "Alice Example",
              "slug": "alice_example",
              "office": "Mayor",
              "first_seen_election": "May 2, 2026 General Election"
            },
            {
              "name": "Bob Example",
              "slug": "bob_example",
              "office": "Councilmember At-Large",
              "first_seen_election": "May 2, 2026 General Election"
            }
          ]
        }"#;
        fs::write(&snapshot_path, snapshot).expect("write snapshot");
        fs::create_dir_all(dossiers_dir.join("alice_example")).expect("mkdir alice");
        fs::create_dir_all(dossiers_dir.join("legacy_folder")).expect("mkdir legacy");

        let report = reconcile(&snapshot_path, &dossiers_dir).expect("reconcile");
        assert_eq!(report.summary.filing_candidates, 2);
        assert_eq!(report.summary.matched, 1);
        assert_eq!(report.summary.filings_only, 1);
        assert_eq!(report.summary.dossiers_only, 1);
        assert_eq!(report.filings_only[0].slug, "bob_example");
        assert_eq!(report.dossiers_only[0], "legacy_folder");
    }
}
