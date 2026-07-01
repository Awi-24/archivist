use std::path::{Path, PathBuf};

pub const ARCHIVIST_DIR: &str = ".archivist";

const SUBDIRS: &[&str] = &[
    "db",
    "logs",
    "pdfs",
    "results",
    "protocols",
    "protocols/versions",
];

/// Root of all Archivist artifacts inside a user-selected project folder.
pub fn archivist_root(project_dir: &Path) -> PathBuf {
    project_dir.join(ARCHIVIST_DIR)
}

#[allow(dead_code)]
pub fn db_dir(project_dir: &Path) -> PathBuf {
    archivist_root(project_dir).join("db")
}

#[allow(dead_code)]
pub fn logs_dir(project_dir: &Path) -> PathBuf {
    archivist_root(project_dir).join("logs")
}

pub fn pdfs_dir(project_dir: &Path) -> PathBuf {
    archivist_root(project_dir).join("pdfs")
}

pub fn results_dir(project_dir: &Path) -> PathBuf {
    archivist_root(project_dir).join("results")
}

#[allow(dead_code)]
pub fn protocols_dir(project_dir: &Path) -> PathBuf {
    archivist_root(project_dir).join("protocols")
}

#[allow(dead_code)]
pub fn protocol_versions_dir(project_dir: &Path) -> PathBuf {
    archivist_root(project_dir).join("protocols").join("versions")
}

/// Create `.archivist/` and expected subdirectories if they do not exist yet.
pub fn ensure_scaffold(project_dir: &Path) -> anyhow::Result<PathBuf> {
    let root = archivist_root(project_dir);
    std::fs::create_dir_all(&root)?;
    for sub in SUBDIRS {
        std::fs::create_dir_all(root.join(sub))?;
    }

    let manifest_path = root.join("manifest.json");
    if !manifest_path.exists() {
        let manifest = serde_json::json!({
            "version": 1,
            "created_at": chrono::Utc::now().to_rfc3339(),
            "layout": {
                "db": "SQLite exports and local DB snapshots",
                "logs": "Agent and pipeline logs",
                "pdfs": "Downloaded full-text PDFs",
                "results": "Screening outputs and PRISMA reports",
                "protocols": "Review protocol documents",
                "protocols/versions": "Versioned protocol revisions"
            }
        });
        std::fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&manifest)?,
        )?;
    }

    Ok(root)
}
