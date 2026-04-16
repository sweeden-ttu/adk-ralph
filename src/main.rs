//! Ralph - Multi-Agent Autonomous Development System
//!
//! This is the main entry point for the Ralph CLI.
//!
//! ## Usage
//!
//! ```bash
//! # Run with a project description
//! ralph "Create a CLI calculator in Rust"
//!
//! # Run with environment configuration
//! RALPH_MODEL_PROVIDER=anthropic ralph "Build a REST API"
//! ```

use adk_ralph::{
    AgentEmbeddingStore, AssetsManagerDataAnalystAgent, DebugLevel, InteractiveRepl, PipelinePhase,
    RalphConfig, RalphOrchestrator, RalphOutput, Result, TelemetryConfig,
};
use adk_rust::agent::LlmAgentBuilder;
use adk_rust::runner::{Runner, RunnerConfig};
use adk_rust::session::{CreateRequest, InMemorySessionService, SessionService};
use adk_rust::{Content, Part};
use clap::{Parser, Subcommand, ValueEnum};
use colored::Colorize;
use futures::StreamExt;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::info;

/// Ralph - Multi-Agent Autonomous Development System
#[derive(Parser, Debug)]
#[command(name = "ralph")]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Subcommand to run
    #[command(subcommand)]
    command: Option<Commands>,

    /// Output verbosity level
    #[arg(short = 'd', long, value_enum, global = true)]
    debug: Option<CliDebugLevel>,

    /// Project output directory (overrides RALPH_PROJECT_PATH)
    #[arg(short = 'p', long, global = true)]
    project_path: Option<String>,

    /// Model to use (overrides RALPH_PRD_MODEL). Supports fallback chain:
    /// gemini-3.1-flash -> gemini-3.1-flash-lite -> gemini-2.5-flash
    #[arg(short = 'm', long, global = true)]
    model: Option<String>,

    /// LLM provider for all agents (overrides RALPH_MODEL_PROVIDER).
    /// Supported: openai, anthropic, gemini, ollama, lmstudio, hugging-face-inference-provider,
    /// llama-serve (llama.cpp), perplexity, opencode-zen
    #[arg(long, global = true)]
    provider: Option<String>,

    /// Project description (when no subcommand is used)
    #[arg(trailing_var_arg = true)]
    prompt: Vec<String>,
}

/// CLI debug level (maps to DebugLevel)
#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliDebugLevel {
    /// Only errors and final status
    Minimal,
    /// Human-readable progress (default)
    Normal,
    /// Detailed output with tool calls
    Verbose,
    /// Full debug output
    Debug,
}

impl From<CliDebugLevel> for DebugLevel {
    fn from(cli: CliDebugLevel) -> Self {
        match cli {
            CliDebugLevel::Minimal => DebugLevel::Minimal,
            CliDebugLevel::Normal => DebugLevel::Normal,
            CliDebugLevel::Verbose => DebugLevel::Verbose,
            CliDebugLevel::Debug => DebugLevel::Debug,
        }
    }
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Run the full pipeline from prompt to completion
    Run {
        /// Project description
        #[arg(required = true)]
        prompt: Vec<String>,
    },
    /// Resume from a specific phase
    Resume {
        /// Phase to resume from (requirements, design, implementation)
        #[arg(long, default_value = "requirements")]
        phase: String,
        /// Project description (required for requirements phase)
        prompt: Vec<String>,
    },
    /// Show current status
    Status,
    /// Validate configuration
    Config,
    /// Start interactive chat mode
    Chat {
        /// Resume previous session
        #[arg(long)]
        resume: bool,

        /// Auto-approve all changes without confirmation
        #[arg(long)]
        auto_approve: bool,
    },
    /// Run pipeline + asset discovery setup in parallel
    ParallelUpdate {
        /// Project description
        #[arg(required = true)]
        prompt: Vec<String>,
        /// Asset library output file under ll/_data
        #[arg(
            long,
            default_value = "/Users/sweeden/projects/ll/_data/asset_library.json"
        )]
        library_path: String,
    },
    /// Iterative run where outputs feed next round
    Iterate {
        /// Project description
        #[arg(required = true)]
        prompt: Vec<String>,
        /// Number of iterative rounds (>=1)
        #[arg(long, default_value_t = 2)]
        rounds: u8,
        /// Asset library output file under ll/_data
        #[arg(
            long,
            default_value = "/Users/sweeden/projects/ll/_data/asset_library.json"
        )]
        library_path: String,
    },
    /// Summarize files and print a hierarchical directory tree
    Summarize {
        /// File paths to summarize
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
}

/// Initialize telemetry based on configuration and debug level.
fn init_telemetry(
    config: &TelemetryConfig,
    debug_level: DebugLevel,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    use tracing_subscriber::{EnvFilter, fmt, prelude::*};

    // Determine log level based on debug level
    let log_level = match debug_level {
        DebugLevel::Minimal | DebugLevel::Normal => "error", // Suppress INFO logs for clean output
        DebugLevel::Verbose => "warn",
        DebugLevel::Debug => &config.log_level, // Use configured level for debug mode
    };

    // For minimal/normal, we want clean output without tracing logs
    if matches!(debug_level, DebugLevel::Minimal | DebugLevel::Normal) {
        let filter =
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(log_level));
        tracing_subscriber::registry()
            .with(fmt::layer().with_target(false))
            .with(filter)
            .init();
        return Ok(());
    }

    if !config.enabled {
        // If telemetry is disabled, just set up basic logging
        let filter =
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(log_level));
        tracing_subscriber::registry()
            .with(fmt::layer().with_target(false))
            .with(filter)
            .init();
        return Ok(());
    }

    // Use adk-telemetry for full telemetry support (verbose/debug modes)
    if let Some(ref endpoint) = config.otlp_endpoint {
        // Initialize with OTLP export for distributed tracing and metrics
        adk_rust::telemetry::init_with_otlp(&config.service_name, endpoint)?;
    } else {
        // Initialize basic telemetry with console logging
        adk_rust::telemetry::init_telemetry(&config.service_name)?;
    }

    Ok(())
}

fn _print_banner() {
    println!(
        "{}",
        r#"
  ____       _       _     
 |  _ \ __ _| |_ __ | |__  
 | |_) / _` | | '_ \| '_ \ 
 |  _ < (_| | | |_) | | | |
 |_| \_\__,_|_| .__/|_| |_|
              |_|          
"#
        .cyan()
    );
    println!(
        "{}",
        "Multi-Agent Autonomous Development System".bright_white()
    );
    println!();
}

fn print_config(config: &RalphConfig) {
    println!("{}", "Configuration:".yellow().bold());
    println!(
        "  PRD Agent:       {} ({}) {}",
        config.agents.prd_model.provider.cyan(),
        config.agents.prd_model.model_name,
        if config.agents.prd_model.thinking_enabled {
            "[thinking]".green()
        } else {
            "".normal()
        }
    );
    println!(
        "  Architect Agent: {} ({}) {}",
        config.agents.architect_model.provider.cyan(),
        config.agents.architect_model.model_name,
        if config.agents.architect_model.thinking_enabled {
            "[thinking]".green()
        } else {
            "".normal()
        }
    );
    println!(
        "  Ralph Loop:      {} ({})",
        config.agents.ralph_model.provider.cyan(),
        config.agents.ralph_model.model_name
    );
    println!(
        "  Orchestrator:    {} ({})",
        config.agents.orchestrator_model.provider.cyan(),
        config.agents.orchestrator_model.model_name
    );
    if !config.agents.additional_models.is_empty() {
        for (name, model) in &config.agents.additional_models {
            println!(
                "  Agent [{}]: {} ({})",
                name,
                model.provider.cyan(),
                model.model_name
            );
        }
    }
    println!("  Max Iterations:  {}", config.max_iterations);
    println!(
        "  Debug Level:     {}",
        config.debug_level.to_string().cyan()
    );
    println!("  Project Path:    {}", config.project_path);
    println!();
}

fn print_status(orchestrator: &RalphOrchestrator) {
    println!("{}", "Pipeline Status:".yellow().bold());
    println!(
        "  Current Phase: {}",
        orchestrator.phase().to_string().cyan()
    );
    println!();

    // Check for existing artifacts
    println!("{}", "Artifacts:".yellow().bold());

    let prd_status = if orchestrator.prd_exists() {
        "✓ exists".green()
    } else {
        "✗ not found".red()
    };
    println!("  PRD ({}): {}", orchestrator.config().prd_path, prd_status);

    let design_status = if orchestrator.design_exists() {
        "✓ exists".green()
    } else {
        "✗ not found".red()
    };
    println!(
        "  Design ({}): {}",
        orchestrator.config().design_path,
        design_status
    );

    let tasks_status = if orchestrator.tasks_exist() {
        "✓ exists".green()
    } else {
        "✗ not found".red()
    };
    println!(
        "  Tasks ({}): {}",
        orchestrator.config().tasks_path,
        tasks_status
    );

    println!();
}

fn parse_phase(phase_str: &str) -> Result<PipelinePhase> {
    match phase_str.to_lowercase().as_str() {
        "requirements" | "req" | "prd" => Ok(PipelinePhase::Requirements),
        "design" | "arch" | "architect" => Ok(PipelinePhase::Design),
        "implementation" | "impl" | "loop" => Ok(PipelinePhase::Implementation),
        _ => Err(adk_ralph::RalphError::Configuration(format!(
            "Unknown phase: {}. Valid phases: requirements, design, implementation",
            phase_str
        ))),
    }
}

async fn run_pipeline(config: RalphConfig, prompt: &str) -> Result<()> {
    let mut orchestrator = RalphOrchestrator::new(config)?;

    println!("{}", "Starting Ralph Pipeline...".green().bold());
    println!();

    // Run the full pipeline
    let status = orchestrator.run(prompt).await?;

    // Print final status
    println!();
    println!("{}", "Pipeline Complete!".green().bold());
    println!("{}", status);

    Ok(())
}

async fn resume_pipeline(config: RalphConfig, phase: PipelinePhase, prompt: &str) -> Result<()> {
    let mut orchestrator = RalphOrchestrator::new(config)?;

    // Skip to the specified phase
    orchestrator.skip_to_phase(phase)?;

    println!(
        "{} {}",
        "Resuming from phase:".green().bold(),
        phase.to_string().cyan()
    );
    println!();

    // Resume the pipeline
    let status = orchestrator.resume(prompt).await?;

    // Print final status
    println!();
    println!("{}", "Pipeline Complete!".green().bold());
    println!("{}", status);

    Ok(())
}

async fn run_parallel_update(config: RalphConfig, prompt: &str, library_path: &str) -> Result<()> {
    let assets_agent = AssetsManagerDataAnalystAgent::new(library_path);
    let embedding_store = AgentEmbeddingStore::new(
        PathBuf::from(&config.project_path).join(".ralph/agent_embeddings.json"),
    );
    let cfg = config.clone();

    println!("{}", "Starting parallel-update...".green().bold());
    println!(
        "{} {}",
        "Asset library:".green().bold(),
        assets_agent.library_path().display()
    );
    println!();

    let assets_task = async {
        assets_agent.ensure_library()?;
        assets_agent.seed_from_prompt(prompt)?;
        embedding_store.append_event(
            "assets_manager_data_analyst_agent",
            prompt.to_string(),
            format!("library_seeded={}", assets_agent.library_path().display()),
        )?;
        Ok::<(), adk_ralph::RalphError>(())
    };
    let pipeline_task = run_pipeline(cfg, prompt);
    let (_assets_done, _pipeline_done) = tokio::try_join!(assets_task, pipeline_task)?;

    Ok(())
}

async fn run_iterate_pipeline(
    config: RalphConfig,
    prompt: &str,
    rounds: u8,
    library_path: &str,
) -> Result<()> {
    let rounds = rounds.max(1);
    let assets_agent = AssetsManagerDataAnalystAgent::new(library_path);
    let embedding_store = AgentEmbeddingStore::new(
        PathBuf::from(&config.project_path).join(".ralph/agent_embeddings.json"),
    );
    assets_agent.ensure_library()?;
    assets_agent.seed_from_prompt(prompt)?;
    embedding_store.append_event(
        "assets_manager_data_analyst_agent",
        prompt.to_string(),
        format!("library_seeded={}", assets_agent.library_path().display()),
    )?;

    println!(
        "{} {} {}",
        "Starting iterative pipeline for".green().bold(),
        rounds.to_string().cyan(),
        "round(s)...".green().bold()
    );

    for round in 1..=rounds {
        println!();
        println!(
            "{} {}",
            "Iteration round".yellow().bold(),
            round.to_string().cyan()
        );

        if round == 1 {
            run_pipeline(config.clone(), prompt).await?;
        } else {
            let iterative_prompt = format!(
                "{prompt}\n\nIterative peer-review round {round}: use outputs from prd.md, design.md, tasks.json, and progress to improve quality, fix gaps, and tighten tests/documentation."
            );
            resume_pipeline(
                config.clone(),
                PipelinePhase::Implementation,
                &iterative_prompt,
            )
            .await?;
        }
    }

    Ok(())
}

/// Run the interactive chat mode.
///
/// This starts a REPL session where users can interact with Ralph
/// through natural conversation.
///
/// ## Arguments
///
/// * `config` - Ralph configuration
/// * `resume` - Whether to resume a previous session
/// * `auto_approve` - Whether to auto-approve changes without confirmation
///
/// ## Requirements Validated
///
/// - 1.1: WHEN the user runs `ralph chat`, THE System SHALL start an interactive REPL session
/// - 4.2: WHEN the user runs `ralph chat --resume`, THE System SHALL restore the previous session
/// - 6.3: WHERE the user runs with `--auto-approve`, THE System SHALL skip confirmations
async fn run_interactive_chat(config: RalphConfig, resume: bool, auto_approve: bool) -> Result<()> {
    use std::path::PathBuf;

    // Determine project path from config
    let project_path = PathBuf::from(&config.project_path);

    // Build the interactive REPL
    let mut repl = InteractiveRepl::builder()
        .config(config)
        .project_path(&project_path)
        .resume(resume)
        .auto_approve(auto_approve)
        .build()
        .await?;

    // Run the REPL loop
    repl.run().await?;

    Ok(())
}

#[derive(Debug, Default)]
struct TreeNode {
    dirs: BTreeMap<String, TreeNode>,
    files: BTreeMap<String, String>,
}

impl TreeNode {
    fn insert(&mut self, relative_path: &Path, summary: String) {
        let mut current = self;
        let components: Vec<_> = relative_path.components().collect();
        if components.is_empty() {
            return;
        }

        for component in &components[..components.len().saturating_sub(1)] {
            let name = component.as_os_str().to_string_lossy().to_string();
            current = current.dirs.entry(name).or_default();
        }

        if let Some(last) = components.last() {
            let filename = last.as_os_str().to_string_lossy().to_string();
            current.files.insert(filename, summary);
        }
    }

    fn print_root(&self) {
        self.print_children("");
    }

    fn print_children(&self, prefix: &str) {
        let mut entries: Vec<(bool, String)> = Vec::new();
        entries.extend(self.dirs.keys().map(|name| (true, name.clone())));
        entries.extend(self.files.keys().map(|name| (false, name.clone())));

        let total = entries.len();
        for (idx, (is_dir, name)) in entries.into_iter().enumerate() {
            let is_last = idx + 1 == total;
            let branch = if is_last { "└── " } else { "├── " };
            let child_prefix = if is_last { "    " } else { "│   " };

            if is_dir {
                println!("{}{}{}/", prefix, branch, name.blue().bold());
                if let Some(child) = self.dirs.get(&name) {
                    child.print_children(&format!("{}{}", prefix, child_prefix));
                }
            } else if let Some(summary) = self.files.get(&name) {
                println!("{}{}{} — {}", prefix, branch, name.green(), summary);
            }
        }
    }
}

async fn summarize_file_with_llm(config: &RalphConfig, file_path: &Path, content: &str) -> Result<String> {
    let llm = adk_ralph::models::create_llm_from_config(&config.agents.orchestrator_model).await?;
    let session_service: Arc<dyn SessionService> = Arc::new(InMemorySessionService::new());
    let session_id = format!("file-summary-{}", uuid::Uuid::new_v4());
    session_service
        .create(CreateRequest {
            app_name: "ralph-file-summarizer".to_string(),
            user_id: "user".to_string(),
            session_id: Some(session_id.clone()),
            state: HashMap::new(),
        })
        .await
        .map_err(|e| adk_ralph::RalphError::Agent {
            agent: "summarizer".to_string(),
            message: format!("Failed to create summarizer session: {}", e),
        })?;

    let agent = LlmAgentBuilder::new("file-summarizer")
        .description("Summarizes source files in one sentence")
        .model(llm)
        .instruction(
            "You summarize code and text files. Return exactly one clear sentence that explains what the file does. Do not include bullets, labels, markdown, or surrounding quotes.",
        )
        .build()
        .map_err(|e| adk_ralph::RalphError::Agent {
            agent: "summarizer".to_string(),
            message: e.to_string(),
        })?;

    let runner = Runner::new(RunnerConfig {
        app_name: "ralph-file-summarizer".to_string(),
        agent: Arc::new(agent),
        session_service,
        artifact_service: None,
        memory_service: None,
        plugin_manager: None,
        compaction_config: None,
        run_config: None,
    })
    .map_err(|e| adk_ralph::RalphError::Agent {
        agent: "summarizer".to_string(),
        message: e.to_string(),
    })?;

    let truncated_content = build_compact_excerpt(content, 3_500);
    let prompt = format!(
        "File path: {}\n\nFile contents:\n{}\n\nReturn one sentence only.",
        file_path.display(),
        truncated_content
    );

    let user_content = Content {
        role: "user".to_string(),
        parts: vec![Part::Text { text: prompt }],
    };

    let mut stream = runner
        .run("user".to_string(), session_id, user_content)
        .await
        .map_err(|e| adk_ralph::RalphError::Agent {
            agent: "summarizer".to_string(),
            message: e.to_string(),
        })?;

    let mut response = String::new();
    while let Some(event_result) = stream.next().await {
        let event = event_result.map_err(|e| adk_ralph::RalphError::Agent {
            agent: "summarizer".to_string(),
            message: e.to_string(),
        })?;
        if let Some(content) = &event.llm_response.content {
            for part in &content.parts {
                if let Part::Text { text } = part {
                    response.push_str(text);
                }
            }
        }
    }

    let normalized = response
        .trim()
        .replace('\n', " ")
        .trim_matches('"')
        .to_string();
    Ok(normalized)
}

fn build_compact_excerpt(content: &str, max_chars: usize) -> String {
    let total_chars = content.chars().count();
    if total_chars <= max_chars {
        return content.to_string();
    }

    let head_chars = max_chars / 2;
    let tail_chars = max_chars - head_chars;
    let head: String = content.chars().take(head_chars).collect();
    let tail: String = content
        .chars()
        .rev()
        .take(tail_chars)
        .collect::<String>()
        .chars()
        .rev()
        .collect();

    format!(
        "{}\n\n[... content omitted for length ...]\n\n{}",
        head, tail
    )
}

fn fallback_file_summary(path: &Path, content: &str) -> String {
    let filename = path.file_name().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("txt") {
        format!("{} is a documentation file that outlines project information and usage details.", filename)
    } else if ext.eq_ignore_ascii_case("rs") {
        format!("{} is a Rust source file that defines part of the application logic.", filename)
    } else if ext.eq_ignore_ascii_case("json") {
        format!("{} is a JSON data file used by the project pipeline.", filename)
    } else if content.lines().count() < 5 {
        format!("{} is a small file used by the project.", filename)
    } else {
        format!("{} is a project file whose contents are used by the workflow.", filename)
    }
}

fn collect_files_recursively(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];

    while let Some(current) = stack.pop() {
        let entries = match fs::read_dir(&current) {
            Ok(entries) => entries,
            Err(err) => {
                eprintln!(
                    "{} {} ({})",
                    "Unreadable directory:".yellow(),
                    current.display(),
                    err
                );
                continue;
            }
        };

        for entry_result in entries {
            let entry = match entry_result {
                Ok(entry) => entry,
                Err(err) => {
                    eprintln!("{} {} ({})", "Unreadable entry:".yellow(), current.display(), err);
                    continue;
                }
            };

            let path = entry.path();
            let file_type = match entry.file_type() {
                Ok(ft) => ft,
                Err(err) => {
                    eprintln!("{} {} ({})", "Unreadable type:".yellow(), path.display(), err);
                    continue;
                }
            };

            if file_type.is_dir() {
                stack.push(path);
            } else if file_type.is_file() {
                files.push(path);
            }
        }
    }

    files.sort();
    files
}

async fn run_file_summarizer(config: RalphConfig, files: &[PathBuf]) -> Result<()> {
    let cwd = std::env::current_dir().map_err(|e| adk_ralph::RalphError::Configuration(e.to_string()))?;
    let mut tree = TreeNode::default();
    let mut seen = BTreeSet::new();

    for input_path in files {
        let path = if input_path.is_absolute() {
            input_path.clone()
        } else {
            cwd.join(input_path)
        };

        if !path.exists() {
            eprintln!("{} {} (skipped)", "Missing file:".yellow(), path.display());
            continue;
        }
        let expanded_paths = if path.is_dir() {
            collect_files_recursively(&path)
        } else {
            vec![path]
        };

        for file_path in expanded_paths {
            if !seen.insert(file_path.clone()) {
                continue;
            }

            let content = match fs::read_to_string(&file_path) {
                Ok(text) => text,
                Err(err) => {
                    eprintln!(
                        "{} {} ({})",
                        "Unreadable file:".yellow(),
                        file_path.display(),
                        err
                    );
                    continue;
                }
            };

            println!("{} {}", "Summarizing".cyan().bold(), file_path.display());
            let summary = match summarize_file_with_llm(&config, &file_path, &content).await {
                Ok(s) if !s.trim().is_empty() => s,
                Ok(_) => fallback_file_summary(&file_path, &content),
                Err(err) => {
                    eprintln!(
                        "{} {} (falling back to local heuristic summary)",
                        "LLM summarization failed:".yellow(),
                        err
                    );
                    fallback_file_summary(&file_path, &content)
                }
            };
            let relative = file_path
                .strip_prefix(&cwd)
                .map_or_else(|_| file_path.as_path(), |p| p);
            tree.insert(relative, summary);
        }
    }

    println!();
    println!("{}", "File Summary Tree".green().bold());
    tree.print_root();
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load .env file from current directory
    match dotenvy::dotenv() {
        Ok(path) => {
            // .env loaded successfully
            eprintln!("Loaded config from: {}", path.display());
        }
        Err(_) => {
            // No .env file found - that's okay, will use env vars or defaults
        }
    }

    // Parse command line arguments
    let cli = Cli::parse();

    // Load configuration
    let mut config = match RalphConfig::from_env() {
        Ok(c) => c,
        Err(e) => {
            let cwd = std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| ".".to_string());

            eprintln!("{}: {}", "Configuration Error".red().bold(), e);
            eprintln!();
            eprintln!("Create a {} file at:", ".env".cyan());
            eprintln!("  {}", format!("{}/.env", cwd).yellow());
            eprintln!();
            eprintln!("With contents:");
            eprintln!("  # Required: API key for your provider");
            eprintln!("  GEMINI_API_KEY=your-api-key");
            eprintln!("  # or ANTHROPIC_API_KEY=your-api-key");
            eprintln!("  # or OPENAI_API_KEY=your-api-key");
            eprintln!();
            eprintln!("  # Optional: customize project output location");
            eprintln!("  RALPH_PROJECT_PATH=/path/to/project");
            eprintln!();
            eprintln!("See {} for all options.", "adk-ralph/.env.example".cyan());
            std::process::exit(1);
        }
    };

    // Override from CLI if provided
    if let Some(debug_level) = cli.debug {
        config.debug_level = debug_level.into();
    }
    if let Some(ref path) = cli.project_path {
        config.project_path = path.clone();
    }
    if let Some(ref provider) = cli.provider {
        config.agents.prd_model.provider = provider.clone();
        config.agents.architect_model.provider = provider.clone();
        config.agents.ralph_model.provider = provider.clone();
        config.agents.orchestrator_model.provider = provider.clone();
        for additional in config.agents.additional_models.values_mut() {
            additional.provider = provider.clone();
        }
    }
    if let Some(ref model) = cli.model {
        config.agents.prd_model.model_name = model.clone();
        config.agents.architect_model.model_name = model.clone();
        config.agents.ralph_model.model_name = model.clone();
        config.agents.orchestrator_model.model_name = model.clone();
        for additional in config.agents.additional_models.values_mut() {
            additional.model_name = model.clone();
        }
    }

    // Initialize telemetry
    if let Err(e) = init_telemetry(&config.telemetry, config.debug_level) {
        eprintln!("{}: {}", "Telemetry Warning".yellow(), e);
        eprintln!("Continuing without full telemetry support...");
    }

    // Create output handler for banner (respects debug level)
    let output = RalphOutput::new(config.debug_level);

    // Print banner (only at normal and above)
    output.banner();

    // Handle commands
    match cli.command {
        Some(Commands::Run { prompt }) => {
            let prompt_str = prompt.join(" ");
            if prompt_str.is_empty() {
                eprintln!("{}", "Error: Project description is required".red());
                std::process::exit(1);
            }

            print_config(&config);
            info!("Starting Ralph with prompt: {}", prompt_str);
            println!("{} {}", "Project:".green().bold(), prompt_str);
            println!();

            run_pipeline(config, &prompt_str).await?;
        }

        Some(Commands::Resume { phase, prompt }) => {
            let phase = parse_phase(&phase)?;
            let prompt_str = prompt.join(" ");

            // Prompt is required for requirements phase
            if phase == PipelinePhase::Requirements && prompt_str.is_empty() {
                eprintln!(
                    "{}",
                    "Error: Project description is required for requirements phase".red()
                );
                std::process::exit(1);
            }

            print_config(&config);
            resume_pipeline(config, phase, &prompt_str).await?;
        }

        Some(Commands::Status) => {
            let orchestrator = RalphOrchestrator::new(config)?;
            print_status(&orchestrator);
        }

        Some(Commands::Config) => {
            print_config(&config);
            println!("{}", "Configuration is valid!".green());
        }

        Some(Commands::Chat {
            resume,
            auto_approve,
        }) => {
            run_interactive_chat(config, resume, auto_approve).await?;
        }

        Some(Commands::ParallelUpdate {
            prompt,
            library_path,
        }) => {
            let prompt_str = prompt.join(" ");
            if prompt_str.is_empty() {
                eprintln!("{}", "Error: Project description is required".red());
                std::process::exit(1);
            }
            print_config(&config);
            run_parallel_update(config, &prompt_str, &library_path).await?;
        }

        Some(Commands::Iterate {
            prompt,
            rounds,
            library_path,
        }) => {
            let prompt_str = prompt.join(" ");
            if prompt_str.is_empty() {
                eprintln!("{}", "Error: Project description is required".red());
                std::process::exit(1);
            }
            print_config(&config);
            run_iterate_pipeline(config, &prompt_str, rounds, &library_path).await?;
        }

        Some(Commands::Summarize { files }) => {
            if files.is_empty() {
                eprintln!("{}", "Error: At least one file path is required".red());
                std::process::exit(1);
            }
            run_file_summarizer(config, &files).await?;
        }

        None => {
            // No subcommand - use prompt directly
            let prompt_str = cli.prompt.join(" ");
            if prompt_str.is_empty() {
                eprintln!("{}", "Usage: ralph <project description>".yellow());
                eprintln!();
                eprintln!("Examples:");
                eprintln!("  ralph \"Create a CLI calculator in Rust\"");
                eprintln!("  ralph \"Build a REST API for a todo app in Python\"");
                eprintln!();
                eprintln!("Commands:");
                eprintln!("  ralph run <prompt>     Run the full pipeline");
                eprintln!("  ralph resume [--phase] Resume from a specific phase");
                eprintln!("  ralph parallel-update  Run all agents in parallel mode");
                eprintln!("  ralph iterate          Run iterative peer-review rounds");
                eprintln!("  ralph summarize <...>  Summarize files as a tree");
                eprintln!("  ralph chat             Start interactive chat mode");
                eprintln!("  ralph status           Show current status");
                eprintln!("  ralph config           Validate configuration");
                eprintln!();
                eprintln!("Chat Options:");
                eprintln!("  ralph chat --resume       Resume previous session");
                eprintln!("  ralph chat --auto-approve Skip change confirmations");
                std::process::exit(1);
            }

            print_config(&config);
            info!("Starting Ralph with prompt: {}", prompt_str);
            println!("{} {}", "Project:".green().bold(), prompt_str);
            println!();

            run_pipeline(config, &prompt_str).await?;
        }
    }

    // Shutdown telemetry to flush any pending spans
    adk_rust::telemetry::shutdown_telemetry();

    Ok(())
}
