# System Design: 13-human-in-the-loop

## Design Goal

Implement the pattern described in `13-Human-in-the-Loop.md` with concrete components, execution flow, and tests.

## Prompt Alignment Matrix

| Concept ID | Prompt Concept | Design Component | Verification |
|---|---|---|---|
| C01 | **HITL** integrates human intelligence and judgment into AI workflows. | `PatternStep1` + `ConceptEvaluator1` | unit test `test_concept_c01` + integration trace assertion |
| C02 | It's crucial for **safety, ethics, and effectiveness** in complex scenarios. | `PatternStep2` + `ConceptEvaluator2` | unit test `test_concept_c02` + integration trace assertion |
| C03 | Key aspects include **human oversight, intervention, feedback for learning, and decision augmentation**. | `PatternStep3` + `ConceptEvaluator3` | unit test `test_concept_c03` + integration trace assertion |
| C04 | **Escalation policies** are essential for agents to know when to hand off to humans. | `PatternStep4` + `ConceptEvaluator4` | unit test `test_concept_c04` + integration trace assertion |
| C05 | Primary drawbacks are **lack of scalability** and **dependency on skilled domain experts**. | `PatternStep5` + `ConceptEvaluator5` | unit test `test_concept_c05` + integration trace assertion |

## Architecture Overview

```mermaid
flowchart TD
  Ingress[Pattern Request] --> Planner[Concept Planner]
  Planner --> Executor[Concept Step Executor]
  Executor --> Trace[Alignment Trace Emitter]
  Trace --> Validator[Coverage Validator]
  Validator --> Egress[Pattern Response + Artifacts]
```

## Components

- `Concept Planner`: converts prompt concepts into ordered execution steps.
- `Concept Step Executor`: runs each concept-specific behavior module.
- `Alignment Trace Emitter`: logs concept coverage and outcomes.
- `Coverage Validator`: enforces 100% concept mapping before success.
- `Provider Adapter`: normalizes runtime/provider differences.

## Data Contracts

- `PatternRequest`: `{ trace_id, input_state, config, selected_provider }`
- `PatternTrace`: `{ concept_id, component, status, output_ref }`
- `PatternResponse`: `{ output_state, concept_coverage, traces, errors }`

## Testing Strategy

- Unit tests per concept component.
- Integration test asserting full prompt concept coverage.
- Regression test against golden traces for deterministic behavior.
