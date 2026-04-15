use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilingCandidate {
    pub name: String,
    pub slug: String,
    pub office: String,
    pub first_seen_election: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(default)]
    pub candidates: Vec<FilingCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationSummary {
    pub filing_candidates: usize,
    pub dossier_folders: usize,
    pub matched: usize,
    pub filings_only: usize,
    pub dossiers_only: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationReport {
    pub generated_at: String,
    pub snapshot_path: String,
    pub dossiers_dir: String,
    pub summary: ReconciliationSummary,
    pub matched: Vec<FilingCandidate>,
    pub filings_only: Vec<FilingCandidate>,
    pub dossiers_only: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineQuestion {
    pub id: String,
    pub text: String,
    pub expected_outcome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineExperiment {
    pub question_id: String,
    pub test_case: String,
    pub route_primary: String,
    pub route_secondary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineOutput {
    pub generated_at: String,
    pub focus_profile: String,
    pub topic: String,
    pub questions: Vec<PipelineQuestion>,
    pub experiments: Vec<PipelineExperiment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub coverage: u8,
    pub consistency: u8,
    pub testability: u8,
    pub telemetry: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputGrade {
    pub letter: String,
    pub score: u8,
    pub breakdown: ScoreBreakdown,
    pub rationale: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImprovementItem {
    pub id: String,
    pub priority: String,
    pub area: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierPlacement {
    pub city: String,
    pub office: String,
    pub candidate_slug: String,
    pub recommended_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierOrganizationPlan {
    pub generated_at: String,
    pub root: String,
    pub placements: Vec<DossierPlacement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchTask {
    pub id: String,
    pub candidate_slug: String,
    pub query: String,
    pub purpose: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiValidationTestCase {
    pub id: String,
    pub candidate_slug: String,
    pub page_url: String,
    pub assertion_text: String,
    pub selector_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsMention {
    pub title: String,
    pub url: String,
    pub publisher: String,
    pub published_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateResearchProfile {
    pub candidate_slug: String,
    pub city: String,
    pub office: String,
    pub full_name: String,
    pub address: String,
    pub headshot_url: String,
    pub social_links: Vec<String>,
    pub biography: String,
    pub candidate_website: String,
    pub news_mentions: Vec<NewsMention>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateFieldScores {
    pub address: u8,
    pub headshot: u8,
    pub social_links: u8,
    pub biography: u8,
    pub website: u8,
    pub news_mentions: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateProfileGrade {
    pub candidate_slug: String,
    pub overall: u8,
    pub letter: String,
    pub field_scores: CandidateFieldScores,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateResearchLoopOutput {
    pub generated_at: String,
    pub profiles: Vec<CandidateResearchProfile>,
    pub grades: Vec<CandidateProfileGrade>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JekyllPublishReport {
    pub generated_at: String,
    pub jekyll_root: String,
    pub candidate_pages_written: usize,
    pub data_files_written: usize,
    pub selenium_hooks_written: usize,
}

#[derive(Debug, Clone)]
pub struct A2ACodeMessage {
    pub function_name: String,
    pub file_path: String,
    pub line_number: u32,
    pub column_number: u32,
    pub detail: String,
}

impl A2ACodeMessage {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("code.function.name".to_owned(), Value::String(self.function_name.clone()));
        m.insert("code.file.path".to_owned(), Value::String(self.file_path.clone()));
        m.insert(
            "code.line.number".to_owned(),
            Value::Number(serde_json::Number::from(self.line_number)),
        );
        m.insert(
            "code.column.number".to_owned(),
            Value::Number(serde_json::Number::from(self.column_number)),
        );
        m.insert("message.detail".to_owned(), Value::String(self.detail.clone()));
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct ArtifactRecord {
    pub filename: String,
    pub version: String,
    pub hash: String,
}

impl ArtifactRecord {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("artifact.filename".to_owned(), Value::String(self.filename.clone()));
        m.insert("artifact.version".to_owned(), Value::String(self.version.clone()));
        m.insert("artifact.hash".to_owned(), Value::String(self.hash.clone()));
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct DbTelemetryEvent {
    pub server_address: String,
    pub server_port: u16,
    pub db_operation_name: String,
    pub db_collection_name: String,
    pub db_response_status_code: Option<String>,
    pub error_type: Option<String>,
}

impl DbTelemetryEvent {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("server.address".to_owned(), Value::String(self.server_address.clone()));
        m.insert(
            "server.port".to_owned(),
            Value::Number(serde_json::Number::from(self.server_port)),
        );
        m.insert(
            "db.operation.name".to_owned(),
            Value::String(self.db_operation_name.clone()),
        );
        m.insert(
            "db.collection.name".to_owned(),
            Value::String(self.db_collection_name.clone()),
        );
        if let Some(code) = &self.db_response_status_code {
            m.insert("db.response.status_code".to_owned(), Value::String(code.clone()));
        }
        if let Some(err) = &self.error_type {
            m.insert("error.type".to_owned(), Value::String(err.clone()));
        }
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct DestinationAttributes {
    pub destination_address: String,
    pub destination_port: u16,
}

impl DestinationAttributes {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert(
            "destination.address".to_owned(),
            Value::String(self.destination_address.clone()),
        );
        m.insert(
            "destination.port".to_owned(),
            Value::Number(serde_json::Number::from(self.destination_port)),
        );
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct FileAttributes {
    pub file_name: String,
    pub file_path: String,
    pub file_directory: String,
    pub file_extension: String,
    pub file_size: u64,
    pub file_modified: String,
}

impl FileAttributes {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("file.name".to_owned(), Value::String(self.file_name.clone()));
        m.insert("file.path".to_owned(), Value::String(self.file_path.clone()));
        m.insert(
            "file.directory".to_owned(),
            Value::String(self.file_directory.clone()),
        );
        m.insert(
            "file.extension".to_owned(),
            Value::String(self.file_extension.clone()),
        );
        m.insert(
            "file.size".to_owned(),
            Value::Number(serde_json::Number::from(self.file_size)),
        );
        m.insert(
            "file.modified".to_owned(),
            Value::String(self.file_modified.clone()),
        );
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct FeatureFlagEvaluationEvent {
    pub feature_flag_key: String,
    pub feature_flag_provider_name: String,
    pub feature_flag_result_variant: String,
    pub feature_flag_context_id: String,
    pub feature_flag_result_reason: String,
}

impl FeatureFlagEvaluationEvent {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert(
            "event.name".to_owned(),
            Value::String("feature_flag.evaluation".to_owned()),
        );
        m.insert(
            "feature_flag.key".to_owned(),
            Value::String(self.feature_flag_key.clone()),
        );
        m.insert(
            "feature_flag.provider.name".to_owned(),
            Value::String(self.feature_flag_provider_name.clone()),
        );
        m.insert(
            "feature_flag.result.variant".to_owned(),
            Value::String(self.feature_flag_result_variant.clone()),
        );
        m.insert(
            "feature_flag.context.id".to_owned(),
            Value::String(self.feature_flag_context_id.clone()),
        );
        m.insert(
            "feature_flag.result.reason".to_owned(),
            Value::String(self.feature_flag_result_reason.clone()),
        );
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct GenAiInferenceEvent {
    pub gen_ai_provider_name: String,
    pub gen_ai_operation_name: String,
    pub gen_ai_request_model: String,
    pub gen_ai_response_model: String,
    pub server_address: String,
    pub server_port: u16,
}

impl GenAiInferenceEvent {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert(
            "event.name".to_owned(),
            Value::String("gen_ai.client.inference.operation.details".to_owned()),
        );
        m.insert(
            "gen_ai.provider.name".to_owned(),
            Value::String(self.gen_ai_provider_name.clone()),
        );
        m.insert(
            "gen_ai.operation.name".to_owned(),
            Value::String(self.gen_ai_operation_name.clone()),
        );
        m.insert(
            "gen_ai.request.model".to_owned(),
            Value::String(self.gen_ai_request_model.clone()),
        );
        m.insert(
            "gen_ai.response.model".to_owned(),
            Value::String(self.gen_ai_response_model.clone()),
        );
        m.insert(
            "server.address".to_owned(),
            Value::String(self.server_address.clone()),
        );
        m.insert(
            "server.port".to_owned(),
            Value::Number(serde_json::Number::from(self.server_port)),
        );
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct GenAiMetric {
    pub metric_name: String,
    pub value: f64,
    pub gen_ai_provider_name: String,
    pub gen_ai_operation_name: String,
    pub gen_ai_request_model: String,
    pub gen_ai_response_model: String,
    pub server_address: String,
    pub server_port: u16,
}

impl GenAiMetric {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("metric.name".to_owned(), Value::String(self.metric_name.clone()));
        m.insert(
            "metric.value".to_owned(),
            Value::Number(
                serde_json::Number::from_f64(self.value)
                    .unwrap_or_else(|| serde_json::Number::from(0)),
            ),
        );
        m.insert(
            "gen_ai.provider.name".to_owned(),
            Value::String(self.gen_ai_provider_name.clone()),
        );
        m.insert(
            "gen_ai.operation.name".to_owned(),
            Value::String(self.gen_ai_operation_name.clone()),
        );
        m.insert(
            "gen_ai.request.model".to_owned(),
            Value::String(self.gen_ai_request_model.clone()),
        );
        m.insert(
            "gen_ai.response.model".to_owned(),
            Value::String(self.gen_ai_response_model.clone()),
        );
        m.insert(
            "server.address".to_owned(),
            Value::String(self.server_address.clone()),
        );
        m.insert(
            "server.port".to_owned(),
            Value::Number(serde_json::Number::from(self.server_port)),
        );
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct GenAiSpan {
    pub span_kind: String,
    pub span_name: String,
    pub gen_ai_provider_name: String,
    pub gen_ai_operation_name: String,
    pub gen_ai_request_model: String,
    pub server_address: String,
    pub server_port: u16,
}

impl GenAiSpan {
    pub fn as_semantic_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("span.kind".to_owned(), Value::String(self.span_kind.clone()));
        m.insert("span.name".to_owned(), Value::String(self.span_name.clone()));
        m.insert(
            "gen_ai.provider.name".to_owned(),
            Value::String(self.gen_ai_provider_name.clone()),
        );
        m.insert(
            "gen_ai.operation.name".to_owned(),
            Value::String(self.gen_ai_operation_name.clone()),
        );
        m.insert(
            "gen_ai.request.model".to_owned(),
            Value::String(self.gen_ai_request_model.clone()),
        );
        m.insert(
            "server.address".to_owned(),
            Value::String(self.server_address.clone()),
        );
        m.insert(
            "server.port".to_owned(),
            Value::Number(serde_json::Number::from(self.server_port)),
        );
        Value::Object(m)
    }
}
