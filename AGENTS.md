# AGENTS.md — Ralph Development System

## Run Commands

```bash
# Full pipeline from prompt
cargo run -- "Your project idea"

# Interactive REPL
cargo run -- chat
cargo run -- chat --resume  # Resume previous session

# Run tests
cargo test

# Validate config
cargo run -- config
```

## Architecture

Three-agent pipeline: PRD Agent → Architect Agent → Ralph Loop Agent.

File-driven development: projects output `prd.md`, `design.md`, `tasks.json`, `progress.json` alongside source code.

## Provider Configuration

Set via `.env` or environment variables:

| Provider | API Key | Default Model |
|----------|---------|---------------|
| `gemini` | `GEMINI_API_KEY` | `ibm/granite-4-h-tiny` |
| `anthropic` | `ANTHROPIC_API_KEY` | `claude-haiku-4-5-20251001` |
| `openai` | `OPENAI_API_KEY` | `gpt-oss-20b` |
| `ollama` | (none) | `granite4:3b` |
| `lmstudio` | `LM_STUDIO_API_KEY` | `google/gemma-3-4b` |

Per-agent override: `RALPH_PRD_PROVIDER`, `RALPH_PRD_MODEL`, `RALPH_ARCHITECT_PROVIDER`, `RALPH_ARCHITECT_MODEL`, `RALPH_LOOP_PROVIDER`, `RALPH_LOOP_MODEL`.

## Known Quirks

- **Loop agent model**: Defaults to `gemini-2.5-flash`, NOT Gemini 3. Gemini 3 requires thought signatures which `adk-rust` v0.3.2 doesn't support for multi-turn tool calling.

- **Rust edition**: Requires Rust 2024 edition (`rust-version = "1.85.0"` in Cargo.toml).

- **Telemetry**: Enabled by default. Set `RALPH_TELEMETRY_ENABLED=false` to disable.

## Tool Reference

| Tool | Purpose |
|------|---------|
| `FileTool` | File read/write/list/delete |
| `GitTool` | status, add, commit, diff |
| `TestTool` | Run tests (auto-detects language) |
| `TaskTool` | Get next pending task |
| `RunProjectTool` | Build, run, test project |
| `ProgressTool` | Append to progress log |

## Key Env Variables

```
RALPH_PROJECT_PATH=.           # Where to create project files
RALPH_DEBUG_LEVEL=normal     # minimal|normal|verbose|debug
RALPH_MAX_ITERATIONS=50     # Loop agent limit
RALPH_MAX_TASK_RETRIES=3    # Failed task retries
```