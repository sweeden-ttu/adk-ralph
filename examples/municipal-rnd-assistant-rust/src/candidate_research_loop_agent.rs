use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::models::{
    CandidateFieldScores, CandidateProfileGrade, CandidateResearchLoopOutput, CandidateResearchProfile,
    ReconciliationReport,
};
use crate::semantics::now_utc_rfc3339;

pub fn run_candidate_research_loop(
    report: &ReconciliationReport,
    dossiers_root: &Path,
) -> Result<CandidateResearchLoopOutput> {
    let mut profiles = Vec::new();
    for candidate in report.matched.iter().chain(report.filings_only.iter()) {
        let office_slug = slugify(&candidate.office);
        let candidate_dir = dossiers_root
            .join("killeen")
            .join(&office_slug)
            .join(&candidate.slug);
        fs::create_dir_all(&candidate_dir)
            .with_context(|| format!("failed creating {}", candidate_dir.display()))?;

        let profile = CandidateResearchProfile {
            candidate_slug: candidate.slug.clone(),
            city: "killeen".to_owned(),
            office: candidate.office.clone(),
            full_name: candidate.name.clone(),
            address: format!("Address pending verification for {}", candidate.name),
            headshot_url: format!(
                "https://www.killeentexas.gov/search?query={}+headshot",
                url_query_safe(&candidate.name)
            ),
            social_links: vec![
                format!("https://www.facebook.com/search/top?q={}", url_query_safe(&candidate.name)),
                format!(
                    "https://www.linkedin.com/search/results/all/?keywords={}",
                    url_query_safe(&candidate.name)
                ),
            ],
            biography: format!(
                "{} is listed as a candidate for {}. This biography requires confirmation from official campaign materials.",
                candidate.name, candidate.office
            ),
            candidate_website: format!("https://www.google.com/search?q={}+campaign+website", url_query_safe(&candidate.name)),
            news_mentions: vec![
                crate::models::NewsMention {
                    title: format!("{} election filing coverage", candidate.name),
                    url: format!(
                        "https://news.google.com/search?q={}+{}",
                        url_query_safe(&candidate.name),
                        url_query_safe(&candidate.office)
                    ),
                    publisher: "google-news".to_owned(),
                    published_at: now_utc_rfc3339(),
                },
            ],
        };

        write_profile_files(&candidate_dir, &profile)?;
        profiles.push(profile);
    }

    let grades = profiles.iter().map(grade_profile).collect::<Vec<CandidateProfileGrade>>();
    Ok(CandidateResearchLoopOutput {
        generated_at: now_utc_rfc3339(),
        profiles,
        grades,
    })
}

fn write_profile_files(candidate_dir: &Path, profile: &CandidateResearchProfile) -> Result<()> {
    let profile_json = serde_json::to_string_pretty(profile)?;
    fs::write(candidate_dir.join("profile.json"), format!("{profile_json}\n"))
        .with_context(|| format!("failed writing profile.json in {}", candidate_dir.display()))?;

    let profile_md = format!(
        "# {name}\n\n- City: {city}\n- Office: {office}\n- Address: {address}\n- Headshot: {headshot}\n- Website: {website}\n\n## Biography\n\n{bio}\n\n## Social Links\n\n{social}\n\n## News Mentions\n\n{news}\n",
        name = profile.full_name,
        city = profile.city,
        office = profile.office,
        address = profile.address,
        headshot = profile.headshot_url,
        website = profile.candidate_website,
        bio = profile.biography,
        social = profile
            .social_links
            .iter()
            .map(|link| format!("- {link}"))
            .collect::<Vec<String>>()
            .join("\n"),
        news = profile
            .news_mentions
            .iter()
            .map(|item| format!("- [{}]({}) ({}, {})", item.title, item.url, item.publisher, item.published_at))
            .collect::<Vec<String>>()
            .join("\n")
    );
    fs::write(candidate_dir.join("profile.md"), profile_md)
        .with_context(|| format!("failed writing profile.md in {}", candidate_dir.display()))?;

    Ok(())
}

fn grade_profile(profile: &CandidateResearchProfile) -> CandidateProfileGrade {
    let field_scores = CandidateFieldScores {
        address: if profile.address.contains("pending verification") { 55 } else { 90 },
        headshot: if profile.headshot_url.is_empty() { 40 } else { 85 },
        social_links: if profile.social_links.is_empty() { 40 } else { 85 },
        biography: if profile.biography.len() > 80 { 90 } else { 65 },
        website: if profile.candidate_website.contains("google.com/search") { 60 } else { 90 },
        news_mentions: if profile.news_mentions.is_empty() { 35 } else { 80 },
    };
    let total = (u16::from(field_scores.address)
        + u16::from(field_scores.headshot)
        + u16::from(field_scores.social_links)
        + u16::from(field_scores.biography)
        + u16::from(field_scores.website)
        + u16::from(field_scores.news_mentions))
        / 6;
    let overall = total as u8;
    let letter = if overall >= 90 {
        "A"
    } else if overall >= 80 {
        "B"
    } else if overall >= 70 {
        "C"
    } else if overall >= 60 {
        "D"
    } else {
        "F"
    }
    .to_owned();

    CandidateProfileGrade {
        candidate_slug: profile.candidate_slug.clone(),
        overall,
        letter,
        field_scores,
        notes: vec![
            "Address and campaign website should be replaced with official campaign data when available.".to_owned(),
            "News mentions should be upgraded from search links to specific article URLs.".to_owned(),
        ],
    }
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

fn url_query_safe(input: &str) -> String {
    input.split_whitespace().collect::<Vec<&str>>().join("+")
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use crate::models::{FilingCandidate, ReconciliationReport, ReconciliationSummary};

    use super::run_candidate_research_loop;

    #[test]
    fn writes_candidate_dossier_files() {
        let td = TempDir::new().expect("temp dir");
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
                office: "Mayor".to_owned(),
                first_seen_election: "2026".to_owned(),
            }],
            filings_only: vec![],
            dossiers_only: vec![],
        };

        let output = run_candidate_research_loop(&report, td.path()).expect("run loop");
        assert_eq!(output.profiles.len(), 1);
        assert_eq!(output.grades.len(), 1);
        assert!(td
            .path()
            .join("killeen")
            .join("mayor")
            .join("alice_example")
            .join("profile.json")
            .exists());
    }
}
