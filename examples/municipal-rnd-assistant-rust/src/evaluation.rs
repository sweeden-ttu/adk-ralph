use crate::models::{
    DossierOrganizationPlan, DossierPlacement, ImprovementItem, OutputGrade, PipelineOutput, ReconciliationReport,
    ScoreBreakdown, UiValidationTestCase, WebSearchTask,
};
use crate::semantics::now_utc_rfc3339;

pub fn grade_output(
    pipeline: &PipelineOutput,
    reconciliation: &ReconciliationReport,
    ui_case_count: usize,
    web_task_count: usize,
) -> OutputGrade {
    let coverage = score_coverage(reconciliation);
    let consistency = score_consistency(reconciliation);
    let testability = score_testability(pipeline, ui_case_count, web_task_count);
    let telemetry = 90;
    let total = ((u16::from(coverage) + u16::from(consistency) + u16::from(testability) + u16::from(telemetry)) / 4)
        as u8;
    let letter = if total >= 90 {
        "A"
    } else if total >= 80 {
        "B"
    } else if total >= 70 {
        "C"
    } else if total >= 60 {
        "D"
    } else {
        "F"
    };

    OutputGrade {
        letter: letter.to_owned(),
        score: total,
        breakdown: ScoreBreakdown {
            coverage,
            consistency,
            testability,
            telemetry,
        },
        rationale: vec![
            format!("Matched candidates: {}", reconciliation.summary.matched),
            format!("Filing-only candidates: {}", reconciliation.summary.filings_only),
            format!("Questions generated: {}", pipeline.questions.len()),
            format!("Experiments generated: {}", pipeline.experiments.len()),
            format!("UI test cases generated: {}", ui_case_count),
            format!("Web search tasks generated: {}", web_task_count),
        ],
    }
}

pub fn build_improvements(reconciliation: &ReconciliationReport) -> Vec<ImprovementItem> {
    let mut items = vec![
        ImprovementItem {
            id: "improve-001".to_owned(),
            priority: "high".to_owned(),
            area: "dossier-structure".to_owned(),
            action: "Move municipal dossiers to city/office/candidate hierarchy and keep slug aliases.".to_owned(),
        },
        ImprovementItem {
            id: "improve-002".to_owned(),
            priority: "high".to_owned(),
            area: "web-validation".to_owned(),
            action: "Run daily web search tasks to verify candidate filing and campaign references.".to_owned(),
        },
        ImprovementItem {
            id: "improve-003".to_owned(),
            priority: "medium".to_owned(),
            area: "ui-regression".to_owned(),
            action: "Execute Selenium candidate-page checks after every snapshot update.".to_owned(),
        },
    ];

    if reconciliation.summary.filings_only > 0 {
        items.push(ImprovementItem {
            id: "improve-004".to_owned(),
            priority: "high".to_owned(),
            area: "coverage-gap".to_owned(),
            action: "Create missing candidate dossiers for filing-only records.".to_owned(),
        });
    }

    items
}

pub fn build_dossier_plan(reconciliation: &ReconciliationReport, root: &str) -> DossierOrganizationPlan {
    let mut placements = Vec::new();
    for candidate in reconciliation.matched.iter().chain(reconciliation.filings_only.iter()) {
        let office_slug = slugify(&candidate.office);
        let recommended_path = format!("{}/killeen/{}/{}", root, office_slug, candidate.slug);
        placements.push(DossierPlacement {
            city: "killeen".to_owned(),
            office: candidate.office.clone(),
            candidate_slug: candidate.slug.clone(),
            recommended_path,
        });
    }

    DossierOrganizationPlan {
        generated_at: now_utc_rfc3339(),
        root: root.to_owned(),
        placements,
    }
}

pub fn build_web_search_tasks(reconciliation: &ReconciliationReport) -> Vec<WebSearchTask> {
    reconciliation
        .matched
        .iter()
        .chain(reconciliation.filings_only.iter())
        .enumerate()
        .map(|(idx, candidate)| WebSearchTask {
            id: format!("web-{idx:03}"),
            candidate_slug: candidate.slug.clone(),
            query: format!(
                "\"{}\" {} site:killeentexas.gov OR site:bellcountytx.com",
                candidate.name, candidate.office
            ),
            purpose: "Validate candidate information against city and county records.".to_owned(),
        })
        .collect()
}

pub fn build_ui_validation_cases(reconciliation: &ReconciliationReport) -> Vec<UiValidationTestCase> {
    reconciliation
        .matched
        .iter()
        .chain(reconciliation.filings_only.iter())
        .enumerate()
        .map(|(idx, candidate)| UiValidationTestCase {
            id: format!("ui-{idx:03}"),
            candidate_slug: candidate.slug.clone(),
            page_url: "https://www.killeentexas.gov/650/Elections".to_owned(),
            assertion_text: candidate.name.clone(),
            selector_hint: "body".to_owned(),
        })
        .collect()
}

pub fn selenium_test_template(cases: &[UiValidationTestCase]) -> String {
    let cases_json = serde_json::to_string_pretty(cases).unwrap_or_else(|_| "[]".to_owned());
    format!(
        r#"import json
from pathlib import Path

import pytest
from selenium.webdriver.common.by import By
from selenium.webdriver.remote.webdriver import WebDriver

CASES = json.loads(
    Path(__file__).with_name("candidate_ui_cases.json").read_text(encoding="utf-8")
)


@pytest.mark.integration
@pytest.mark.parametrize("case", CASES, ids=[c["id"] for c in CASES])
def test_candidate_information_visible(stealth_chrome: WebDriver, case: dict) -> None:
    driver = stealth_chrome
    driver.get(case["page_url"])
    body = driver.find_element(By.CSS_SELECTOR, case.get("selector_hint", "body"))
    assert case["assertion_text"] in body.text
"#
    )
    .replace(
        "CASES = json.loads(\n    Path(__file__).with_name(\"candidate_ui_cases.json\").read_text(encoding=\"utf-8\")\n)\n",
        &format!(
            "CASES = json.loads(\n    Path(__file__).with_name(\"candidate_ui_cases.json\").read_text(encoding=\"utf-8\")\n)\n# Generated cases snapshot:\n# {}\n",
            cases_json.replace('\n', "\n# ")
        ),
    )
}

fn score_coverage(reconciliation: &ReconciliationReport) -> u8 {
    let total = reconciliation.summary.filing_candidates.max(1) as f64;
    let matched = reconciliation.summary.matched as f64;
    ((matched / total) * 100.0).round() as u8
}

fn score_consistency(reconciliation: &ReconciliationReport) -> u8 {
    let total =
        (reconciliation.summary.filing_candidates + reconciliation.summary.dossier_folders).max(1) as f64;
    let mismatches = (reconciliation.summary.filings_only + reconciliation.summary.dossiers_only) as f64;
    (100.0 - ((mismatches / total) * 100.0)).round() as u8
}

fn score_testability(pipeline: &PipelineOutput, ui_case_count: usize, web_task_count: usize) -> u8 {
    let q = pipeline.questions.len() as u8;
    let e = pipeline.experiments.len() as u8;
    let ui = (ui_case_count.min(20) / 2) as u8;
    let web = (web_task_count.min(20) / 2) as u8;
    (70u8 + q.saturating_add(e).saturating_add(ui).saturating_add(web).min(30)).min(100)
}

fn slugify(input: &str) -> String {
    input
        .to_lowercase()
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<&str>>()
        .join("_")
}

#[cfg(test)]
mod tests {
    use crate::models::{FilingCandidate, ReconciliationSummary};

    use super::{build_dossier_plan, grade_output, score_coverage};
    use crate::models::{PipelineOutput, ReconciliationReport};

    #[test]
    fn scores_coverage_expected_range() {
        let report = ReconciliationReport {
            generated_at: "2026-01-01T00:00:00Z".to_owned(),
            snapshot_path: "x".to_owned(),
            dossiers_dir: "y".to_owned(),
            summary: ReconciliationSummary {
                filing_candidates: 4,
                dossier_folders: 3,
                matched: 3,
                filings_only: 1,
                dossiers_only: 0,
            },
            matched: vec![],
            filings_only: vec![],
            dossiers_only: vec![],
        };
        assert_eq!(score_coverage(&report), 75);
    }

    #[test]
    fn creates_city_office_candidate_plan() {
        let report = ReconciliationReport {
            generated_at: "2026-01-01T00:00:00Z".to_owned(),
            snapshot_path: "x".to_owned(),
            dossiers_dir: "y".to_owned(),
            summary: ReconciliationSummary {
                filing_candidates: 1,
                dossier_folders: 1,
                matched: 1,
                filings_only: 0,
                dossiers_only: 0,
            },
            matched: vec![FilingCandidate {
                name: "Alice Example".to_owned(),
                slug: "alice_example".to_owned(),
                office: "Council District 2".to_owned(),
                first_seen_election: "2026".to_owned(),
            }],
            filings_only: vec![],
            dossiers_only: vec![],
        };
        let plan = build_dossier_plan(&report, "dossiers/municipal");
        assert_eq!(plan.placements.len(), 1);
        assert!(plan.placements[0]
            .recommended_path
            .contains("killeen/council_district_2/alice_example"));
    }

    #[test]
    fn grades_pipeline_output() {
        let pipeline = PipelineOutput {
            generated_at: "2026-01-01T00:00:00Z".to_owned(),
            focus_profile: "x".to_owned(),
            topic: "y".to_owned(),
            questions: vec![],
            experiments: vec![],
        };
        let report = ReconciliationReport {
            generated_at: "2026-01-01T00:00:00Z".to_owned(),
            snapshot_path: "x".to_owned(),
            dossiers_dir: "y".to_owned(),
            summary: ReconciliationSummary {
                filing_candidates: 0,
                dossier_folders: 0,
                matched: 0,
                filings_only: 0,
                dossiers_only: 0,
            },
            matched: vec![],
            filings_only: vec![],
            dossiers_only: vec![],
        };
        let grade = grade_output(&pipeline, &report, 0, 0);
        assert!(!grade.letter.is_empty());
    }
}
