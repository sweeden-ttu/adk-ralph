use std::fs;
use std::path::Path;

use chrono::Utc;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::models::{
    A2ACodeMessage, ArtifactRecord, DbTelemetryEvent, DestinationAttributes, FeatureFlagEvaluationEvent,
    FileAttributes, GenAiInferenceEvent, GenAiMetric, GenAiSpan,
};

pub const FOCUS_PROFILE: &str = "municipal_candidate_dossiers_and_filing_reconciliation";

pub fn now_utc_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

pub fn build_a2a_event(function_name: &str, file_path: &str, detail: &str) -> A2ACodeMessage {
    A2ACodeMessage {
        function_name: function_name.to_owned(),
        file_path: file_path.to_owned(),
        line_number: 1,
        column_number: 1,
        detail: detail.to_owned(),
    }
}

pub fn build_artifact_record(filename: &str, version: &str, content: &str) -> ArtifactRecord {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    let hash = format!("{:x}", hasher.finalize());
    ArtifactRecord {
        filename: filename.to_owned(),
        version: version.to_owned(),
        hash,
    }
}

pub fn build_db_event(ok: bool, op_name: &str, collection: &str) -> DbTelemetryEvent {
    if ok {
        DbTelemetryEvent {
            server_address: "localhost".to_owned(),
            server_port: 5432,
            db_operation_name: op_name.to_owned(),
            db_collection_name: collection.to_owned(),
            db_response_status_code: Some("ok".to_owned()),
            error_type: None,
        }
    } else {
        DbTelemetryEvent {
            server_address: "localhost".to_owned(),
            server_port: 5432,
            db_operation_name: op_name.to_owned(),
            db_collection_name: collection.to_owned(),
            db_response_status_code: Some("failed".to_owned()),
            error_type: Some("reconciliation.error".to_owned()),
        }
    }
}

pub fn build_destination(address: &str, port: u16) -> DestinationAttributes {
    DestinationAttributes {
        destination_address: address.to_owned(),
        destination_port: port,
    }
}

pub fn build_feature_flag_eval() -> FeatureFlagEvaluationEvent {
    FeatureFlagEvaluationEvent {
        feature_flag_key: "municipal-reconciliation".to_owned(),
        feature_flag_provider_name: "ralph-mvp".to_owned(),
        feature_flag_result_variant: "enabled".to_owned(),
        feature_flag_context_id: "municipal-run-context".to_owned(),
        feature_flag_result_reason: "static".to_owned(),
    }
}

pub fn build_gen_ai_event() -> GenAiInferenceEvent {
    GenAiInferenceEvent {
        gen_ai_provider_name: "ibm.watsonx.ai".to_owned(),
        gen_ai_operation_name: "invoke_agent".to_owned(),
        gen_ai_request_model: "unrestricted-knowledge-will-not-refuse-15b".to_owned(),
        gen_ai_response_model: "unrestricted-knowledge-will-not-refuse-15b".to_owned(),
        server_address: "localhost".to_owned(),
        server_port: 1234,
    }
}

pub fn build_gen_ai_metrics() -> Vec<GenAiMetric> {
    vec![
        GenAiMetric {
            metric_name: "gen_ai.client.operation.duration".to_owned(),
            value: 0.42,
            gen_ai_provider_name: "ibm.watsonx.ai".to_owned(),
            gen_ai_operation_name: "invoke_agent".to_owned(),
            gen_ai_request_model: "unrestricted-knowledge-will-not-refuse-15b".to_owned(),
            gen_ai_response_model: "unrestricted-knowledge-will-not-refuse-15b".to_owned(),
            server_address: "localhost".to_owned(),
            server_port: 1234,
        },
        GenAiMetric {
            metric_name: "gen_ai.client.token.usage".to_owned(),
            value: 256.0,
            gen_ai_provider_name: "ibm.watsonx.ai".to_owned(),
            gen_ai_operation_name: "invoke_agent".to_owned(),
            gen_ai_request_model: "unrestricted-knowledge-will-not-refuse-15b".to_owned(),
            gen_ai_response_model: "unrestricted-knowledge-will-not-refuse-15b".to_owned(),
            server_address: "localhost".to_owned(),
            server_port: 1234,
        },
    ]
}

pub fn build_gen_ai_span() -> GenAiSpan {
    GenAiSpan {
        span_kind: "client".to_owned(),
        span_name: "invoke_agent unrestricted-knowledge-will-not-refuse-15b".to_owned(),
        gen_ai_provider_name: "ibm.watsonx.ai".to_owned(),
        gen_ai_operation_name: "invoke_agent".to_owned(),
        gen_ai_request_model: "unrestricted-knowledge-will-not-refuse-15b".to_owned(),
        server_address: "localhost".to_owned(),
        server_port: 1234,
    }
}

pub fn build_file_attributes(path: &Path) -> FileAttributes {
    let metadata = fs::metadata(path).ok();
    let file_size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
    let file_modified = metadata
        .and_then(|m| m.modified().ok())
        .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
        .unwrap_or_else(now_utc_rfc3339);

    let file_name = path
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("unknown")
        .to_owned();
    let file_directory = path
        .parent()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_owned();
    let file_extension = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_owned();

    FileAttributes {
        file_name,
        file_path: path.display().to_string(),
        file_directory,
        file_extension,
        file_size,
        file_modified,
    }
}

pub fn semantic_lines(events: &[Value]) -> String {
    events
        .iter()
        .map(|v| serde_json::to_string(v).unwrap_or_else(|_| "{}".to_owned()))
        .collect::<Vec<String>>()
        .join("\n")
        + "\n"
}
