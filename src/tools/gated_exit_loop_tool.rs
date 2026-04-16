//! `exit_loop` tool that only escalates when `tasks.json` reports all work in a terminal state.
//!
//! ADK's [`LoopAgent`](adk_rust::agent::LoopAgent) stops the entire outer run on the first
//! `escalate` from the stock [`ExitLoopTool`](adk_rust::tool::ExitLoopTool). Models sometimes call
//! `exit_loop` before every task is completed; this wrapper returns a structured refusal instead.

use crate::models::TaskList;
use adk_rust::{Result as AdkResult, Tool, ToolContext};
use async_trait::async_trait;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

/// Same tool name as upstream `ExitLoopTool`, with completion gating on `tasks.json`.
pub struct GatedExitLoopTool {
    tasks_path: PathBuf,
}

impl GatedExitLoopTool {
    pub fn new(tasks_path: PathBuf) -> Self {
        Self { tasks_path }
    }
}

#[async_trait]
impl Tool for GatedExitLoopTool {
    fn name(&self) -> &str {
        "exit_loop"
    }

    fn description(&self) -> &str {
        "Exits the Ralph loop only when every entry in tasks.json is completed, skipped, or blocked. \
If work remains, returns a refusal JSON payload (no exit). Call tasks list/get_next and continue."
    }

    async fn execute(&self, ctx: Arc<dyn ToolContext>, _args: Value) -> AdkResult<Value> {
        let task_list = TaskList::load(&self.tasks_path).map_err(|e| {
            adk_rust::AdkError::Tool(format!(
                "exit_loop could not read tasks file '{}': {}",
                self.tasks_path.display(),
                e
            ))
        })?;

        if !task_list.is_complete() {
            let stats = task_list.get_stats();
            return Ok(json!({
                "exited": false,
                "reason": "Not all tasks are in a terminal state; do not exit yet. Complete or block each task, then call exit_loop again.",
                "completed": stats.completed,
                "pending": stats.pending,
                "in_progress": stats.in_progress,
                "blocked": stats.blocked,
                "total": stats.total
            }));
        }

        let mut actions = ctx.actions();
        actions.escalate = true;
        actions.skip_summarization = true;
        ctx.set_actions(actions);
        Ok(json!({
            "exited": true,
            "message": "All tasks are in a terminal state; loop exit allowed."
        }))
    }
}
