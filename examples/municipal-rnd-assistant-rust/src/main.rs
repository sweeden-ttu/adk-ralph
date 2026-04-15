use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use municipal_rnd_assistant_rust::candidate_research_loop_agent;
use municipal_rnd_assistant_rust::evaluation;
use municipal_rnd_assistant_rust::jekyll_design_editor_agent;
use municipal_rnd_assistant_rust::models::{
    CandidateResearchLoopOutput, DossierOrganizationPlan, ImprovementItem, JekyllPublishReport, OutputGrade,
    ReconciliationReport, UiValidationTestCase, WebSearchTask,
};
use municipal_rnd_assistant_rust::pipeline;
use municipal_rnd_assistant_rust::reconcile;
use municipal_rnd_assistant_rust::semantics::{
    build_a2a_event, build_artifact_record, build_db_event, build_destination, build_feature_flag_eval,
    build_file_attributes, build_gen_ai_event, build_gen_ai_metrics, build_gen_ai_span, now_utc_rfc3339,
    semantic_lines, FOCUS_PROFILE,
};

#[derive(Parser)]
#[command(author, version, about)]
struct Cli {
    #[arg(
        long,
        default_value = "/Users/sweeden/research_paper",
        help = "Path to research_paper root."
    )]
    research_root: PathBuf,
    #[arg(long, default_value = "municipal election candidate dossiers")]
    topic: String,
    #[arg(long, default_value = "output")]
    output_dir: PathBuf,
    #[arg(long, default_value = "/Users/sweeden/ll")]
    jekyll_root: PathBuf,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    RunAll,
    ReconcileOnly,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    fs::create_dir_all(&cli.output_dir)
        .with_context(|| format!("failed to create output dir {}", cli.output_dir.display()))?;

    let command = cli.command.unwrap_or(Commands::RunAll);
    match command {
        Commands::RunAll => run_all(&cli.research_root, &cli.jekyll_root, &cli.topic, &cli.output_dir),
        Commands::ReconcileOnly => run_reconcile(&cli.research_root, &cli.output_dir).map(|_| ()),
    }
}

fn run_all(research_root: &Path, jekyll_root: &Path, topic: &str, output_dir: &Path) -> Result<()> {
    let pipeline_output = pipeline::run_pipeline(topic);
    let pipeline_json = serde_json::to_string_pretty(&pipeline_output)?;
    let pipeline_path = output_dir.join("pipeline_output.json");
    fs::write(&pipeline_path, format!("{pipeline_json}\n"))
        .with_context(|| format!("failed writing {}", pipeline_path.display()))?;

    let reconcile_report = run_reconcile(research_root, output_dir)?;
    let reconcile_json = serde_json::to_string_pretty(&reconcile_report)?;
    let ui_cases = evaluation::build_ui_validation_cases(&reconcile_report);
    let web_search_tasks = evaluation::build_web_search_tasks(&reconcile_report);
    let grade = evaluation::grade_output(
        &pipeline_output,
        &reconcile_report,
        ui_cases.len(),
        web_search_tasks.len(),
    );
    let improvements = evaluation::build_improvements(&reconcile_report);
    let dossier_plan = evaluation::build_dossier_plan(&reconcile_report, "dossiers/municipal");

    let a2a = vec![
        build_a2a_event(
            "run_pipeline",
            "src/pipeline.rs",
            "Generated deterministic municipal dossier R&D questions and experiments.",
        )
        .as_semantic_json(),
        build_a2a_event(
            "reconcile",
            "src/reconcile.rs",
            "Compared filing candidates with municipal dossier directories.",
        )
        .as_semantic_json(),
    ];
    fs::write(output_dir.join("a2a_code_messages.jsonl"), semantic_lines(&a2a))?;

    let destination = vec![build_destination("localhost", 1234).as_semantic_json()];
    fs::write(
        output_dir.join("destination_attributes.jsonl"),
        semantic_lines(&destination),
    )?;

    let artifacts = vec![
        build_artifact_record("pipeline_output.json", "v0.1.0", &pipeline_json).as_semantic_json(),
        build_artifact_record("reconciliation_report.json", "v0.1.0", &reconcile_json).as_semantic_json(),
    ];
    fs::write(output_dir.join("artifact_registry_records.jsonl"), semantic_lines(&artifacts))?;

    let pipeline_file_attrs = build_file_attributes(&pipeline_path).as_semantic_json();
    let reconciliation_file_attrs =
        build_file_attributes(&output_dir.join("reconciliation_report.json")).as_semantic_json();
    fs::write(
        output_dir.join("file_registry_records.jsonl"),
        semantic_lines(&[pipeline_file_attrs, reconciliation_file_attrs]),
    )?;

    let feature_flag_events = vec![build_feature_flag_eval().as_semantic_json()];
    fs::write(
        output_dir.join("feature_flag_events.jsonl"),
        semantic_lines(&feature_flag_events),
    )?;

    let db_events = vec![build_db_event(true, "candidate.reconciliation", "dossiers.municipal").as_semantic_json()];
    fs::write(output_dir.join("db_telemetry_events.jsonl"), semantic_lines(&db_events))?;

    let gen_ai_events = vec![build_gen_ai_event().as_semantic_json()];
    fs::write(output_dir.join("gen_ai_events.jsonl"), semantic_lines(&gen_ai_events))?;

    let gen_ai_metric_events = build_gen_ai_metrics()
        .into_iter()
        .map(|m| m.as_semantic_json())
        .collect::<Vec<serde_json::Value>>();
    fs::write(
        output_dir.join("gen_ai_metrics.jsonl"),
        semantic_lines(&gen_ai_metric_events),
    )?;

    let gen_ai_spans = vec![build_gen_ai_span().as_semantic_json()];
    fs::write(output_dir.join("gen_ai_spans.jsonl"), semantic_lines(&gen_ai_spans))?;

    fs::write(
        output_dir.join("output_grade.json"),
        format!("{}\n", serde_json::to_string_pretty(&grade)?),
    )?;
    fs::write(
        output_dir.join("improvements.json"),
        format!("{}\n", serde_json::to_string_pretty(&improvements)?),
    )?;
    fs::write(
        output_dir.join("dossier_organization_plan.json"),
        format!("{}\n", serde_json::to_string_pretty(&dossier_plan)?),
    )?;
    fs::write(
        output_dir.join("web_search_tasks.json"),
        format!("{}\n", serde_json::to_string_pretty(&web_search_tasks)?),
    )?;
    fs::write(
        output_dir.join("ui_validation_cases.json"),
        format!("{}\n", serde_json::to_string_pretty(&ui_cases)?),
    )?;

    let candidate_research = run_candidate_research_agent(research_root, &reconcile_report, output_dir)?;
    let jekyll_report = run_jekyll_design_agent(jekyll_root, &candidate_research, &ui_cases, output_dir)?;

    write_research_root_artifacts(
        research_root,
        &grade,
        &improvements,
        &dossier_plan,
        &web_search_tasks,
        &ui_cases,
    )?;

    let summary = serde_json::json!({
        "generated_at": now_utc_rfc3339(),
        "focus_profile": FOCUS_PROFILE,
        "topic": topic,
        "pipeline_output_path": pipeline_path.display().to_string(),
        "reconciliation_output_path": output_dir.join("reconciliation_report.json").display().to_string(),
        "grade_path": output_dir.join("output_grade.json").display().to_string(),
        "improvements_path": output_dir.join("improvements.json").display().to_string(),
        "candidate_research_output_path": output_dir.join("candidate_research_loop_output.json").display().to_string(),
        "jekyll_publish_report_path": output_dir.join("jekyll_publish_report.json").display().to_string(),
        "jekyll_root": jekyll_root.display().to_string(),
        "summary": reconcile_report.summary,
        "candidate_profiles": candidate_research.profiles.len(),
        "candidate_pages_written": jekyll_report.candidate_pages_written,
    });
    fs::write(
        output_dir.join("run_summary.json"),
        format!("{}\n", serde_json::to_string_pretty(&summary)?),
    )?;
    Ok(())
}

fn run_candidate_research_agent(
    research_root: &Path,
    reconcile_report: &ReconciliationReport,
    output_dir: &Path,
) -> Result<CandidateResearchLoopOutput> {
    let dossiers_root = research_root.join("dossiers").join("municipal");
    let output =
        candidate_research_loop_agent::run_candidate_research_loop(reconcile_report, &dossiers_root)?;
    fs::write(
        output_dir.join("candidate_research_loop_output.json"),
        format!("{}\n", serde_json::to_string_pretty(&output)?),
    )?;
    Ok(output)
}

fn run_jekyll_design_agent(
    jekyll_root: &Path,
    candidate_research: &CandidateResearchLoopOutput,
    ui_cases: &[UiValidationTestCase],
    output_dir: &Path,
) -> Result<JekyllPublishReport> {
    let report = jekyll_design_editor_agent::publish_to_jekyll_site(jekyll_root, candidate_research, ui_cases)?;
    fs::write(
        output_dir.join("jekyll_publish_report.json"),
        format!("{}\n", serde_json::to_string_pretty(&report)?),
    )?;
    Ok(report)
}

fn run_reconcile(research_root: &Path, output_dir: &Path) -> Result<ReconciliationReport> {
    let snapshot_path = research_root
        .join("data")
        .join("elections")
        .join("killeen")
        .join("latest_snapshot.json");
    let dossiers_dir = research_root.join("dossiers").join("municipal");
    let report = reconcile::reconcile(&snapshot_path, &dossiers_dir)?;
    let report_path = output_dir.join("reconciliation_report.json");
    let report_json = serde_json::to_string_pretty(&report)?;
    fs::write(report_path, format!("{report_json}\n"))?;
    Ok(report)
}

fn write_research_root_artifacts(
    research_root: &Path,
    grade: &OutputGrade,
    improvements: &[ImprovementItem],
    dossier_plan: &DossierOrganizationPlan,
    web_search_tasks: &[WebSearchTask],
    ui_cases: &[UiValidationTestCase],
) -> Result<()> {
    let election_data_dir = research_root.join("data").join("elections").join("killeen");
    fs::create_dir_all(&election_data_dir)
        .with_context(|| format!("failed creating {}", election_data_dir.display()))?;

    fs::write(
        election_data_dir.join("output_grade.json"),
        format!("{}\n", serde_json::to_string_pretty(&grade)?),
    )?;
    fs::write(
        election_data_dir.join("improvements.json"),
        format!("{}\n", serde_json::to_string_pretty(&improvements)?),
    )?;
    fs::write(
        election_data_dir.join("dossier_organization_plan.json"),
        format!("{}\n", serde_json::to_string_pretty(&dossier_plan)?),
    )?;
    fs::write(
        election_data_dir.join("web_search_tasks.json"),
        format!("{}\n", serde_json::to_string_pretty(&web_search_tasks)?),
    )?;
    fs::write(
        election_data_dir.join("candidate_ui_cases.json"),
        format!("{}\n", serde_json::to_string_pretty(&ui_cases)?),
    )?;

    let selenium_dir = research_root.join("scripts").join("selenium");
    fs::create_dir_all(&selenium_dir).with_context(|| format!("failed creating {}", selenium_dir.display()))?;
    fs::write(
        selenium_dir.join("test_candidate_information_ui.py"),
        evaluation::selenium_test_template(ui_cases),
    )?;
    fs::write(
        selenium_dir.join("candidate_ui_cases.json"),
        format!("{}\n", serde_json::to_string_pretty(&ui_cases)?),
    )?;

    Ok(())
}
