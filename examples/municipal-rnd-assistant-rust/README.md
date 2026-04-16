# Municipal R&D Assistant (Rust MVP)

This example builds a Rust-based municipal election research assistant focused on:

- municipal candidate dossier research and development
- candidate-to-filing reconciliation for election data quality
- semantic convention aligned agent-to-agent communication and artifact logging
- output grading, quality improvement planning, and UI validation generation
- Track A: candidate research loop agent for dossier schema + grading
- Track B: Jekyll design editor agent for `/Users/sweeden/ll` publishing + Selenium hooks

Semantic convention sources:

- `semantic-conventions/model/code/common.yaml`
- `semantic-conventions/model/code/registry.yaml`
- `semantic-conventions/model/artifact/registry.yaml`
- `semantic-conventions/model/destination/common.yaml`
- `semantic-conventions/model/file/registry.yaml`
- `semantic-conventions/model/feature-flags/registry.yaml`
- `semantic-conventions/model/feature-flags/events.yaml`
- `semantic-conventions/model/gen-ai/registry.yaml`
- `semantic-conventions/model/gen-ai/events.yaml`
- `semantic-conventions/model/gen-ai/metrics.yaml`
- `semantic-conventions/model/gen-ai/spans.yaml`
- `semantic-conventions/model/db/common.yaml`

## Run

```bash
cd /Users/sweeden/adk-ralph/examples/municipal-rnd-assistant-rust
cargo run -- --research-root /Users/sweeden/research_paper --jekyll-root /Users/sweeden/ll --topic "killeen municipal candidates" --output-dir output run-all
```

## Reconcile only

```bash
cargo run -- --research-root /Users/sweeden/research_paper --output-dir output reconcile-only
```

## Output artifacts

- `output/pipeline_output.json`
- `output/reconciliation_report.json`
- `output/output_grade.json`
- `output/improvements.json`
- `output/dossier_organization_plan.json`
- `output/web_search_tasks.json`
- `output/ui_validation_cases.json`
- `output/candidate_research_loop_output.json`
- `output/jekyll_publish_report.json`
- `output/run_summary.json`
- `output/a2a_code_messages.jsonl` (`code.*` semantic attributes)
- `output/destination_attributes.jsonl` (`destination.*` semantic attributes)
- `output/artifact_registry_records.jsonl` (`artifact.*` semantic attributes)
- `output/file_registry_records.jsonl` (`file.*` semantic attributes)
- `output/feature_flag_events.jsonl` (`feature_flag.*` + `feature_flag.evaluation`)
- `output/db_telemetry_events.jsonl` (`server.*`, `db.*`, `error.type`)
- `output/gen_ai_events.jsonl` (`gen_ai.*` events)
- `output/gen_ai_metrics.jsonl` (`gen_ai.*` metrics)
- `output/gen_ai_spans.jsonl` (`gen_ai.*` spans)
- `../output/README.md` (cross-repo output/evaluation contract)

## Research root artifacts

Running `run-all` also updates the research root with agent-ready files:

- `/Users/sweeden/research_paper/data/elections/killeen/output_grade.json`
- `/Users/sweeden/research_paper/data/elections/killeen/improvements.json`
- `/Users/sweeden/research_paper/data/elections/killeen/dossier_organization_plan.json`
- `/Users/sweeden/research_paper/data/elections/killeen/web_search_tasks.json`
- `/Users/sweeden/research_paper/data/elections/killeen/candidate_ui_cases.json`
- `/Users/sweeden/research_paper/scripts/selenium/test_candidate_information_ui.py`
- `/Users/sweeden/research_paper/scripts/selenium/candidate_ui_cases.json`

The dossier organization plan is intentionally city/office/candidate so private dossiers can be migrated cleanly over time.

Track B writes candidate pages and verification hooks directly to `/Users/sweeden/ll`:

- `/Users/sweeden/ll/_candidates/<candidate_slug>.md`
- `/Users/sweeden/ll/_data/candidates/killeen/<office_slug>/<candidate_slug>.json`
- `/Users/sweeden/ll/tests/selenium/candidate_ui_cases.json`
- `/Users/sweeden/ll/tests/selenium/test_candidate_pages.py`

## Tests

```bash
cargo test
```
