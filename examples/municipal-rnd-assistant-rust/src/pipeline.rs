use crate::models::{PipelineExperiment, PipelineOutput, PipelineQuestion};
use crate::semantics::{now_utc_rfc3339, FOCUS_PROFILE};

pub fn run_pipeline(topic: &str) -> PipelineOutput {
    let questions = vec![
        PipelineQuestion {
            id: "q1".to_owned(),
            text: format!(
                "Which municipal candidate dossiers are missing evidence for filing alignment? Topic: {}",
                topic
            ),
            expected_outcome: "json".to_owned(),
        },
        PipelineQuestion {
            id: "q2".to_owned(),
            text: "What cleanup actions are needed to normalize candidate names and slugs?".to_owned(),
            expected_outcome: "json".to_owned(),
        },
        PipelineQuestion {
            id: "q3".to_owned(),
            text: "Which filing-linked candidates do not have dossier coverage?".to_owned(),
            expected_outcome: "json".to_owned(),
        },
    ];

    let experiments = vec![
        PipelineExperiment {
            question_id: "q1".to_owned(),
            test_case: "compare filing list against municipal dossier folders".to_owned(),
            route_primary: "rd-agent".to_owned(),
            route_secondary: "adk-ralph".to_owned(),
        },
        PipelineExperiment {
            question_id: "q2".to_owned(),
            test_case: "check deterministic slug normalization collisions".to_owned(),
            route_primary: "adk-ralph".to_owned(),
            route_secondary: "rd-agent".to_owned(),
        },
        PipelineExperiment {
            question_id: "q3".to_owned(),
            test_case: "emit mismatch and reconciliation report".to_owned(),
            route_primary: "rd-agent".to_owned(),
            route_secondary: "adk-ralph".to_owned(),
        },
    ];

    PipelineOutput {
        generated_at: now_utc_rfc3339(),
        focus_profile: FOCUS_PROFILE.to_owned(),
        topic: topic.to_owned(),
        questions,
        experiments,
    }
}
