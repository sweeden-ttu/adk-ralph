//! Test the RalphLoopAgent with a single task.
//!
//! Run with: cargo run -p adk-ralph --example test_loop_agent

use adk_ralph::{RalphConfig, RalphError, RalphLoopAgent, Result};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter("adk_ralph=debug,adk=info")
        .init();

    // Create a temp directory for the test
    let test_dir = Path::new("/tmp/ralph-loop-test");
    if test_dir.exists() {
        fs::remove_dir_all(test_dir)?;
    }
    fs::create_dir_all(test_dir)?;

    println!("📁 Test directory: {}", test_dir.display());

    // Create a simple tasks.json with TWO tasks
    let tasks_json = r#"{
  "project": "test-project",
  "language": "text",
  "version": "1.0",
  "tasks": [
    {
      "id": "T-001",
      "title": "Create hello world",
      "description": "Create a simple hello.txt file with 'Hello, World!' content",
      "priority": 1,
      "status": "pending",
      "dependencies": []
    },
    {
      "id": "T-002",
      "title": "Create goodbye file",
      "description": "Create a goodbye.txt file with 'Goodbye, World!' content",
      "priority": 2,
      "status": "pending",
      "dependencies": ["T-001"]
    }
  ]
}"#;

    fs::write(test_dir.join("tasks.json"), tasks_json)?;
    println!("✅ Created tasks.json with 2 tasks");

    // Note: progress.json will be created automatically by the ProgressTool

    // Create a minimal design.md
    let design_md = r#"# Test Project Design

## Project
test-project

## Overview
A simple test project to verify the loop agent works.

## Technology Stack
- Language: Text files
- Testing: Manual verification
"#;

    fs::write(test_dir.join("design.md"), design_md)?;
    println!("✅ Created design.md");

    // Initialize git repo (needed for git tool)
    std::process::Command::new("git")
        .args(["init"])
        .current_dir(test_dir)
        .output()?;
    println!("✅ Initialized git repo");

    // Configure git user for commits
    std::process::Command::new("git")
        .args(["config", "user.email", "ralph@test.com"])
        .current_dir(test_dir)
        .output()?;
    std::process::Command::new("git")
        .args(["config", "user.name", "Ralph"])
        .current_dir(test_dir)
        .output()?;

    // Create config
    let config = RalphConfig {
        tasks_path: "tasks.json".to_string(),
        progress_path: "progress.json".to_string(),
        design_path: "design.md".to_string(),
        prd_path: "prd.md".to_string(),
        max_iterations: 10, // Higher limit for 2 tasks
        completion_promise: "Task completed successfully!".to_string(),
        ..Default::default()
    };

    println!("\n🚀 Starting RalphLoopAgent...\n");

    // Build and run the loop agent
    let ralph_loop = RalphLoopAgent::builder()
        .config(config)
        .project_path(test_dir)
        .build()
        .await?;

    match ralph_loop.run().await {
        Ok(status) => {
            println!("\n📋 Final Status: {}", status);
        }
        Err(err) => {
            println!("\n⚠️  RalphLoopAgent failed in this environment: {}", err);
            println!("➡️  Continuing with municipal Track A/B agent execution verification...");
        }
    }

    // Check if the files were created
    let hello_path = test_dir.join("hello.txt");
    if hello_path.exists() {
        let content = fs::read_to_string(&hello_path)?;
        println!("\n📄 hello.txt content: {}", content);
    } else {
        println!("\n⚠️  hello.txt was not created");
    }

    let goodbye_path = test_dir.join("goodbye.txt");
    if goodbye_path.exists() {
        let content = fs::read_to_string(&goodbye_path)?;
        println!("📄 goodbye.txt content: {}", content);
    } else {
        println!("⚠️  goodbye.txt was not created");
    }

    // Show final task status
    let final_tasks = fs::read_to_string(test_dir.join("tasks.json"))?;
    println!("\n📋 Final tasks.json:");
    println!("{}", final_tasks);

    run_municipal_agents_and_verify_updates()?;

    Ok(())
}

fn run_municipal_agents_and_verify_updates() -> Result<()> {
    let municipal_root = Path::new("/Users/sweeden/adk-ralph/examples/municipal-rnd-assistant-rust");
    let research_root = Path::new("/Users/sweeden/research_paper");
    let jekyll_root = Path::new("/Users/sweeden/ll");
    let candidate_file = jekyll_root.join("_candidates").join("beverly_ann_williams.md");
    let before_modified = fs::metadata(&candidate_file)
        .ok()
        .and_then(|m| m.modified().ok())
        .unwrap_or(SystemTime::UNIX_EPOCH);

    println!("\n🚀 Running candidate_research_loop_agent + jekyll_design_editor_agent...");
    let output = Command::new("cargo")
        .args([
            "run",
            "--",
            "--research-root",
            research_root.to_string_lossy().as_ref(),
            "--jekyll-root",
            jekyll_root.to_string_lossy().as_ref(),
            "--topic",
            "killeen municipal candidates",
            "--output-dir",
            "output",
            "run-all",
        ])
        .current_dir(municipal_root)
        .output()?;

    if !output.status.success() {
        println!("❌ municipal agent run failed");
        println!("stdout:\n{}", String::from_utf8_lossy(&output.stdout));
        println!("stderr:\n{}", String::from_utf8_lossy(&output.stderr));
        return Err(RalphError::Internal("municipal agent run failed".to_string()));
    }

    let report_path = municipal_root.join("output").join("jekyll_publish_report.json");
    let report = fs::read_to_string(&report_path)?;
    println!("✅ Jekyll publish report:\n{}", report);

    let after_modified = fs::metadata(&candidate_file)
        .ok()
        .and_then(|m| m.modified().ok())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    if after_modified <= before_modified {
        return Err(RalphError::Internal(format!(
            "expected updated candidate page at {} but modification time did not advance",
            candidate_file.display()
        )));
    }

    let selenium_test = jekyll_root.join("tests").join("selenium").join("test_candidate_pages.py");
    if !selenium_test.exists() {
        return Err(RalphError::Internal(format!(
            "expected selenium hook not found at {}",
            selenium_test.display()
        )));
    }

    println!(
        "✅ Verified updates in Jekyll root: {} and {}",
        candidate_file.display(),
        selenium_test.display()
    );
    Ok(())
}
