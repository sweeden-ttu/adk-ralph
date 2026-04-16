# Municipal R&D Output Alignment

This output contract aligns `adk-ralph` orchestration artifacts with `RD-Agent` style evaluation expectations and the `research_paper` validation workflow.

## Required artifacts

- `pipeline_output.json`: top-level run metadata.
- `run_summary.json`: phase durations, iteration counts, and completion state.
- `candidate_research_loop_output.json`: dossier update report with source URLs.
- `jekyll_publish_report.json`: Jekyll content update summary for `/Users/sweeden/ll`.
- `ui_validation_cases.json`: generated Playwright/Selenium validation set.
- `evaluation_bundle.json`: judge-ready payload (`score`, `accuracy_summary`, `error_samples`).

## Evaluation schema

```json
{
  "score": 0.0,
  "accuracy_summary": {
    "factuality": 0.0,
    "citation_coverage": 0.0,
    "ui_validity": 0.0
  },
  "error_samples": [],
  "provenance": {
    "sources": [],
    "generated_at": "ISO-8601"
  }
}
```

## Validation mapping

- **NIST-style validity:** source provenance + reproducibility metadata in every artifact.
- **LLM-as-judge mode:** optional secondary scoring model over dossier/news outputs.
- **Cross-system verification:** Jekyll build + UI integration checks are required before final loop completion.
