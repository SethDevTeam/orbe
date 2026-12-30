//! `br` task tracker adapter (T39: task queue as `br` issues).
//!
//! Opt-in via `ORBE_TASK_QUEUE=br` so local dev, smoke and CI never mutate the
//! repo's `.beads` store by accident. `br` is a local tracker (SPEC C16).

use std::process::Command;

use async_trait::async_trait;

use super::ports::{RepoError, TaskTracker};
use crate::core::TaskState;

pub struct BrTaskTracker;

impl BrTaskTracker {
    fn run(args: &[&str]) -> Result<String, RepoError> {
        let out = Command::new("br")
            .args(args)
            .output()
            .map_err(|e| RepoError::Backend(format!("br spawn: {e}")))?;
        if !out.status.success() {
            return Err(RepoError::Backend(format!(
                "br {} failed: {}",
                args.first().unwrap_or(&""),
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

#[async_trait]
impl TaskTracker for BrTaskTracker {
    async fn track(&self, title: &str) -> Result<String, RepoError> {
        let stdout = Self::run(&["create", title, "-t", "task", "-p", "2", "--json"])?;
        parse_id(&stdout).ok_or_else(|| RepoError::Backend(format!("br create: no id in {stdout}")))
    }

    async fn update(&self, external_id: &str, state: TaskState) -> Result<(), RepoError> {
        match state {
            TaskState::Ready => {
                Self::run(&[
                    "close",
                    external_id,
                    "--reason",
                    "Completed: harness state Ready",
                    "--json",
                ])?;
            }
            TaskState::Working | TaskState::Checking | TaskState::NeedsDecision => {
                Self::run(&["update", external_id, "--status", "in_progress", "--json"])?;
            }
        }
        Ok(())
    }
}

/// `br --json` returns a single object or a one-element array depending on verb.
fn parse_id(stdout: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).ok()?;
    let obj = match &v {
        serde_json::Value::Array(items) => items.first()?,
        other => other,
    };
    obj.get("id").and_then(|id| id.as_str()).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_and_array_json() {
        assert_eq!(
            parse_id(r#"{"id":"orbe-abc"}"#).as_deref(),
            Some("orbe-abc")
        );
        assert_eq!(
            parse_id(r#"[{"id":"orbe-1"},{"id":"orbe-2"}]"#).as_deref(),
            Some("orbe-1")
        );
        assert!(parse_id("not json").is_none());
    }
}
