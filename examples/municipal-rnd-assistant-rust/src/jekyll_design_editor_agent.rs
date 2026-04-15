use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::models::{CandidateResearchLoopOutput, JekyllPublishReport, UiValidationTestCase};
use crate::semantics::now_utc_rfc3339;

pub fn publish_to_jekyll_site(
    jekyll_root: &Path,
    research_output: &CandidateResearchLoopOutput,
    ui_cases: &[UiValidationTestCase],
) -> Result<JekyllPublishReport> {
    let candidates_collection = jekyll_root.join("_candidates");
    let candidates_data_root = jekyll_root.join("_data").join("candidates").join("killeen");
    let selenium_hooks_dir = jekyll_root.join("tests").join("selenium");
    fs::create_dir_all(&candidates_collection)
        .with_context(|| format!("failed creating {}", candidates_collection.display()))?;
    fs::create_dir_all(&candidates_data_root)
        .with_context(|| format!("failed creating {}", candidates_data_root.display()))?;
    fs::create_dir_all(&selenium_hooks_dir)
        .with_context(|| format!("failed creating {}", selenium_hooks_dir.display()))?;

    let mut candidate_pages_written = 0usize;
    let mut data_files_written = 0usize;
    for profile in &research_output.profiles {
        let office_slug = slugify(&profile.office);
        let office_data_dir = candidates_data_root.join(&office_slug);
        fs::create_dir_all(&office_data_dir)
            .with_context(|| format!("failed creating {}", office_data_dir.display()))?;

        let collection_path = candidates_collection.join(format!("{}.md", profile.candidate_slug));
        let page = render_candidate_page(profile);
        fs::write(&collection_path, page)
            .with_context(|| format!("failed writing {}", collection_path.display()))?;
        candidate_pages_written += 1;

        let data_path = office_data_dir.join(format!("{}.json", profile.candidate_slug));
        fs::write(
            &data_path,
            format!("{}\n", serde_json::to_string_pretty(profile)?),
        )
        .with_context(|| format!("failed writing {}", data_path.display()))?;
        data_files_written += 1;
    }

    let ui_cases_path = selenium_hooks_dir.join("candidate_ui_cases.json");
    fs::write(
        &ui_cases_path,
        format!("{}\n", serde_json::to_string_pretty(ui_cases)?),
    )
    .with_context(|| format!("failed writing {}", ui_cases_path.display()))?;

    let selenium_test_path = selenium_hooks_dir.join("test_candidate_pages.py");
    fs::write(&selenium_test_path, selenium_hook_template())
        .with_context(|| format!("failed writing {}", selenium_test_path.display()))?;

    Ok(JekyllPublishReport {
        generated_at: now_utc_rfc3339(),
        jekyll_root: jekyll_root.display().to_string(),
        candidate_pages_written,
        data_files_written,
        selenium_hooks_written: 2,
    })
}

fn render_candidate_page(profile: &crate::models::CandidateResearchProfile) -> String {
    let mentions = profile
        .news_mentions
        .iter()
        .map(|item| format!("- [{}]({}) ({}, {})", item.title, item.url, item.publisher, item.published_at))
        .collect::<Vec<String>>()
        .join("\n");
    let socials = profile
        .social_links
        .iter()
        .map(|link| format!("- {link}"))
        .collect::<Vec<String>>()
        .join("\n");

    format!(
        "---\nlayout: candidate\ntitle: \"{name}\"\ncandidate_slug: \"{slug}\"\ncity: \"{city}\"\noffice: \"{office}\"\naddress: \"{address}\"\nheadshot_url: \"{headshot}\"\ncandidate_website: \"{website}\"\n---\n\n## Biography\n\n{bio}\n\n## Social Media\n\n{socials}\n\n## News Mentions\n\n{mentions}\n",
        name = profile.full_name,
        slug = profile.candidate_slug,
        city = profile.city,
        office = profile.office,
        address = profile.address.replace('\"', "'"),
        headshot = profile.headshot_url,
        website = profile.candidate_website,
        bio = profile.biography,
        socials = socials,
        mentions = mentions
    )
}

fn selenium_hook_template() -> String {
    r#"import json
from pathlib import Path

import pytest
from selenium.webdriver.common.by import By
from selenium.webdriver.remote.webdriver import WebDriver

CASES = json.loads(Path(__file__).with_name("candidate_ui_cases.json").read_text(encoding="utf-8"))


@pytest.mark.integration
@pytest.mark.parametrize("case", CASES, ids=[c["id"] for c in CASES])
def test_candidate_page_content_visible(stealth_chrome: WebDriver, case: dict) -> None:
    driver = stealth_chrome
    driver.get(case["page_url"])
    body = driver.find_element(By.CSS_SELECTOR, case.get("selector_hint", "body"))
    assert case["assertion_text"] in body.text
"#
    .to_owned()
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
    use tempfile::TempDir;

    use crate::models::{CandidateProfileGrade, CandidateResearchLoopOutput, CandidateResearchProfile, NewsMention};

    use super::publish_to_jekyll_site;

    #[test]
    fn writes_candidate_pages_and_data() {
        let td = TempDir::new().expect("temp dir");
        let output = CandidateResearchLoopOutput {
            generated_at: "2026-01-01T00:00:00Z".to_owned(),
            profiles: vec![CandidateResearchProfile {
                candidate_slug: "alice_example".to_owned(),
                city: "killeen".to_owned(),
                office: "Mayor".to_owned(),
                full_name: "Alice Example".to_owned(),
                address: "123 Main St".to_owned(),
                headshot_url: "https://example.com/headshot.jpg".to_owned(),
                social_links: vec!["https://x.com/alice".to_owned()],
                biography: "Sample biography".to_owned(),
                candidate_website: "https://alice.example.com".to_owned(),
                news_mentions: vec![NewsMention {
                    title: "Article".to_owned(),
                    url: "https://news.example.com/article".to_owned(),
                    publisher: "Example News".to_owned(),
                    published_at: "2026-01-01".to_owned(),
                }],
            }],
            grades: vec![CandidateProfileGrade {
                candidate_slug: "alice_example".to_owned(),
                overall: 90,
                letter: "A".to_owned(),
                field_scores: crate::models::CandidateFieldScores {
                    address: 90,
                    headshot: 90,
                    social_links: 90,
                    biography: 90,
                    website: 90,
                    news_mentions: 90,
                },
                notes: vec![],
            }],
        };
        let report = publish_to_jekyll_site(td.path(), &output, &[]).expect("publish");
        assert_eq!(report.candidate_pages_written, 1);
        assert!(td.path().join("_candidates").join("alice_example.md").exists());
    }
}
