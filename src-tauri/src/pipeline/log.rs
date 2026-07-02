use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::ipc::Channel;

use crate::agent::AgentEvent;
use crate::project;

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct LogLine {
    pub ts: String,
    pub level: String,
    pub phase: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper_id: Option<String>,
}

/// Append-only JSONL logger under `.archivist/logs/{review_id}/`.
pub struct PipelineLogger {
    path: PathBuf,
    phase: String,
}

impl PipelineLogger {
    pub fn open(project_dir: &Path, review_id: &str, phase: &str) -> anyhow::Result<Self> {
        let dir = project::logs_dir(project_dir).join(review_id);
        std::fs::create_dir_all(&dir)?;
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S");
        let path = dir.join(format!("{stamp}_{phase}.jsonl"));
        let logger = Self {
            path,
            phase: phase.to_string(),
        };
        logger.write("info", "started", None)?;
        Ok(logger)
    }

    pub fn info(
        &self,
        channel: Option<&Channel<AgentEvent>>,
        message: &str,
        paper_id: Option<&str>,
    ) {
        let _ = self.write("info", message, paper_id);
        self.emit(channel, "info", message, paper_id);
    }

    pub fn warn(
        &self,
        channel: Option<&Channel<AgentEvent>>,
        message: &str,
        paper_id: Option<&str>,
    ) {
        let _ = self.write("warn", message, paper_id);
        self.emit(channel, "warn", message, paper_id);
    }

    pub fn paper_result(
        &self,
        channel: Option<&Channel<AgentEvent>>,
        paper_id: &str,
        status: &str,
        detail: &str,
    ) {
        let msg = format!("{status}: {detail}");
        let _ = self.write("paper", &msg, Some(paper_id));
        self.emit(channel, "paper", &msg, Some(paper_id));
    }

    pub fn completed(&self, channel: Option<&Channel<AgentEvent>>, summary: &str) {
        let _ = self.write("info", &format!("completed: {summary}"), None);
        self.emit(channel, "info", summary, None);
    }

    fn write(&self, level: &str, message: &str, paper_id: Option<&str>) -> anyhow::Result<()> {
        let line = LogLine {
            ts: chrono::Utc::now().to_rfc3339(),
            level: level.to_string(),
            phase: self.phase.clone(),
            message: message.to_string(),
            paper_id: paper_id.map(str::to_string),
        };
        let json = serde_json::to_string(&line)?;
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        writeln!(f, "{json}")?;
        Ok(())
    }

    fn emit(
        &self,
        channel: Option<&Channel<AgentEvent>>,
        level: &str,
        message: &str,
        paper_id: Option<&str>,
    ) {
        if let Some(ch) = channel {
            let _ = ch.send(AgentEvent::PipelineLog {
                phase: self.phase.clone(),
                level: level.to_string(),
                message: message.to_string(),
                paper_id: paper_id.map(str::to_string),
            });
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ProjectFileEntry {
    pub path: String,
    pub relative: String,
    pub kind: String,
}

/// Walk `.archivist/` scaffold for UI file tree.
pub fn list_scaffold_files(project_dir: &Path) -> anyhow::Result<Vec<ProjectFileEntry>> {
    let root = project::archivist_root(project_dir);
    if !root.exists() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    walk_files(&root, &root, &mut out)?;
    out.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(out)
}

fn walk_files(
    base: &Path,
    dir: &Path,
    out: &mut Vec<ProjectFileEntry>,
) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk_files(base, &path, out)?;
        } else if path.is_file() {
            let relative = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let kind = file_kind(&path);
            out.push(ProjectFileEntry {
                path: path.to_string_lossy().into_owned(),
                relative,
                kind,
            });
        }
    }
    Ok(())
}

fn file_kind(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "pdf" => "pdf",
        "md" => "markdown",
        "jsonl" => "log",
        "json" => "json",
        "db" | "sqlite" => "database",
        _ => "other",
    }
    .to_string()
}
