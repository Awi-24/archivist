use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::storage::models::{Checkpoint, Paper, Review};

use super::{archivist_root, db_dir, protocol_versions_dir, protocols_dir};

const PROTOCOL_README: &str = r"# Protocol documents

Versioned review protocols are saved here when the agent calls `save_review_plan`.

- `current.md` — latest protocol for the most recently updated review
- `versions/` — immutable history (`v0001_…md`, `manifest.json`)

Do not edit files in `versions/` by hand; create a new version via the agent.
";

const DB_README: &str = r"# Project database exports

Portable JSON snapshots of review metadata, papers, and checkpoints.

- `project_snapshot.json` — updated when sessions change or the agent saves a plan
- `checkpoints/` — one file per `save_checkpoint` call

The live app database stays in app data; these files are for backup, diffing, and git versioning.
";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProtocolVersionEntry {
    version: u32,
    file: String,
    review_id: String,
    review_name: String,
    saved_at: String,
    research_question: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ProtocolManifest {
    versions: Vec<ProtocolVersionEntry>,
    latest: u32,
}

/// Write README stubs and empty protocol manifest on first scaffold.
pub fn seed_scaffold_docs(project_dir: &Path) -> anyhow::Result<()> {
    let root = archivist_root(project_dir);
    if !root.exists() {
        return Ok(());
    }
    write_if_missing(&protocols_dir(project_dir).join("README.md"), PROTOCOL_README)?;
    write_if_missing(&db_dir(project_dir).join("README.md"), DB_README)?;

    let manifest_path = protocol_versions_dir(project_dir).join("manifest.json");
    if !manifest_path.exists() {
        let manifest = ProtocolManifest::default();
        std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;
    }

    std::fs::create_dir_all(db_dir(project_dir).join("checkpoints"))?;
    std::fs::create_dir_all(root.join("results"))?;
    Ok(())
}

fn write_if_missing(path: &Path, content: &str) -> anyhow::Result<()> {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
    }
    Ok(())
}

/// Append an immutable protocol version and refresh `protocols/current.md`.
pub fn write_protocol_version(
    project_dir: &Path,
    review: &Review,
    research_question: &str,
    protocol_md: &str,
) -> anyhow::Result<String> {
    seed_scaffold_docs(project_dir)?;
    let versions_dir = protocol_versions_dir(project_dir);
    let manifest_path = versions_dir.join("manifest.json");

    let mut manifest: ProtocolManifest = if manifest_path.exists() {
        serde_json::from_str(&std::fs::read_to_string(&manifest_path)?).unwrap_or_default()
    } else {
        ProtocolManifest::default()
    };

    let next = manifest.latest.saturating_add(1);
    let saved_at = chrono::Utc::now().to_rfc3339();
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let short_id = review.id.chars().take(8).collect::<String>();
    let filename = format!("v{next:04}_{stamp}_{short_id}.md");
    let file_path = versions_dir.join(&filename);

    let body = format!(
        "---\n\
         version: {next}\n\
         review_id: {}\n\
         review_name: {}\n\
         saved_at: {saved_at}\n\
         ---\n\n\
         # Research question\n\n\
         {research_question}\n\n\
         {protocol_md}\n",
        review.id,
        review.name,
    );
    std::fs::write(&file_path, &body)?;

    manifest.latest = next;
    manifest.versions.push(ProtocolVersionEntry {
        version: next,
        file: filename.clone(),
        review_id: review.id.clone(),
        review_name: review.name.clone(),
        saved_at: saved_at.clone(),
        research_question: research_question.to_string(),
    });
    std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;

    let current = protocols_dir(project_dir).join("current.md");
    std::fs::write(&current, &body)?;

    Ok(file_path.to_string_lossy().into_owned())
}

/// Export review metadata, papers, and checkpoints to `.archivist/db/`.
pub fn export_project_snapshot(
    project_dir: &Path,
    reviews: &[Review],
    papers_by_review: &[(String, Vec<Paper>)],
    checkpoints_by_review: &[(String, Vec<Checkpoint>)],
) -> anyhow::Result<()> {
    seed_scaffold_docs(project_dir)?;
    let db = db_dir(project_dir);

    let mut papers_map = serde_json::Map::new();
    for (rid, papers) in papers_by_review {
        papers_map.insert(rid.clone(), serde_json::to_value(papers)?);
    }

    let mut checkpoints_map = serde_json::Map::new();
    for (rid, cps) in checkpoints_by_review {
        checkpoints_map.insert(rid.clone(), serde_json::to_value(cps)?);
    }

    let doc = serde_json::json!({
        "version": 1,
        "exported_at": chrono::Utc::now().to_rfc3339(),
        "project_dir": project_dir.to_string_lossy(),
        "reviews": reviews,
        "papers": papers_map,
        "checkpoints": checkpoints_map,
    });

    std::fs::write(
        db.join("project_snapshot.json"),
        serde_json::to_string_pretty(&doc)?,
    )?;
    Ok(())
}

/// Write a single checkpoint export file under `db/checkpoints/`.
pub fn export_checkpoint_file(
    project_dir: &Path,
    review_id: &str,
    checkpoint: &Checkpoint,
) -> anyhow::Result<String> {
    seed_scaffold_docs(project_dir)?;
    let dir = db_dir(project_dir).join("checkpoints");
    std::fs::create_dir_all(&dir)?;

    let safe_label: String = checkpoint
        .label
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let stamp: String = checkpoint
        .created_at
        .chars()
        .filter(|c| *c != ':' && *c != '-')
        .collect();
    let filename = format!("{review_id}_{safe_label}_{stamp}.json");
    let path = dir.join(&filename);
    std::fs::write(&path, serde_json::to_string_pretty(checkpoint)?)?;
    Ok(path.to_string_lossy().into_owned())
}
