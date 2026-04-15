use std::fs;
use std::path::PathBuf;

use municipal_rnd_assistant_rust::reconcile::reconcile;
use tempfile::TempDir;

#[test]
fn reconcile_uses_fixture_and_stable_counts() {
    let td = TempDir::new().expect("tempdir");
    let root = td.path();
    let snapshot_path = root.join("latest_snapshot.json");
    let dossiers_dir = root.join("municipal");
    fs::create_dir_all(&dossiers_dir).expect("mkdir");

    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("latest_snapshot.json");
    fs::copy(&fixture, &snapshot_path).expect("copy fixture");

    fs::create_dir_all(dossiers_dir.join("alice_example")).expect("mkdir alice");
    fs::create_dir_all(dossiers_dir.join("legacy_folder")).expect("mkdir legacy");

    let report = reconcile(&snapshot_path, &dossiers_dir).expect("reconcile");
    assert_eq!(report.summary.filing_candidates, 2);
    assert_eq!(report.summary.matched, 1);
    assert_eq!(report.summary.filings_only, 1);
    assert_eq!(report.summary.dossiers_only, 1);
}
