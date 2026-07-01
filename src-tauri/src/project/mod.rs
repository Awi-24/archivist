pub mod export;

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

/// Normalize a project path for stable comparison (Windows-safe).
pub fn normalize_path(path: &str) -> anyhow::Result<String> {
    let p = Path::new(path.trim());
    let abs = if p.is_absolute() {
        dunce::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
    } else {
        let cwd = std::env::current_dir()?;
        dunce::canonicalize(cwd.join(p)).unwrap_or_else(|_| cwd.join(p))
    };
    Ok(abs.to_string_lossy().into_owned())
}

/// User-selected project folder — never the `.archivist` subfolder itself.
pub fn resolve_project_dir(path: &str) -> anyhow::Result<PathBuf> {
    let normalized = normalize_path(path)?;
    let mut p = PathBuf::from(normalized);
    while p.file_name().and_then(|n| n.to_str()) == Some(ARCHIVIST_DIR) {
        match p.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            Some(parent) => p = parent.to_path_buf(),
            None => break,
        }
    }
    Ok(p)
}

/// Compare two project directories after resolving `.archivist` suffix mistakes.
pub fn project_dirs_equal(a: &str, b: &str) -> bool {
    match (resolve_project_dir(a), resolve_project_dir(b)) {
        (Ok(a), Ok(b)) => {
            fn norm(p: &Path) -> String {
                p.to_string_lossy()
                    .replace('/', "\\")
                    .trim_end_matches('\\')
                    .to_lowercase()
            }
            norm(&a) == norm(&b)
        }
        _ => paths_equal(a, b),
    }
}

/// Case-insensitive path equality (handles slash differences on Windows).
pub fn paths_equal(a: &str, b: &str) -> bool {
    fn norm(s: &str) -> String {
        s.replace('/', "\\").trim_end_matches('\\').to_lowercase()
    }
    match (normalize_path(a), normalize_path(b)) {
        (Ok(a), Ok(b)) => norm(&a) == norm(&b),
        _ => norm(a) == norm(b),
    }
}

fn reviews_registry_path(project_dir: &Path) -> PathBuf {
    archivist_root(project_dir).join("reviews.json")
}

/// Review IDs registered in this project's scaffold.
pub fn list_registered_review_ids(project_dir: &Path) -> Option<Vec<String>> {
    let path = reviews_registry_path(project_dir);
    if !path.exists() {
        return None;
    }
    let raw = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn register_review(project_dir: &Path, review_id: &str) -> anyhow::Result<()> {
    ensure_scaffold(project_dir)?;
    let path = reviews_registry_path(project_dir);
    let mut ids: Vec<String> = if path.exists() {
        serde_json::from_str(&std::fs::read_to_string(&path)?).unwrap_or_default()
    } else {
        vec![]
    };
    if !ids.iter().any(|id| id == review_id) {
        ids.push(review_id.to_string());
        std::fs::write(&path, serde_json::to_string_pretty(&ids)?)?;
    }
    Ok(())
}

pub fn unregister_review(project_dir: &Path, review_id: &str) -> anyhow::Result<()> {
    let path = reviews_registry_path(project_dir);
    if !path.exists() {
        return Ok(());
    }
    let mut ids: Vec<String> = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    ids.retain(|id| id != review_id);
    std::fs::write(&path, serde_json::to_string_pretty(&ids)?)?;
    Ok(())
}

pub fn write_project_context(project_dir: &Path, doc: &serde_json::Value) -> anyhow::Result<()> {
    ensure_scaffold(project_dir)?;
    let path = archivist_root(project_dir).join("project_context.json");
    std::fs::write(&path, serde_json::to_string_pretty(doc)?)?;
    Ok(())
}

/// Strip characters invalid in Windows folder names.
pub fn sanitize_folder_name(name: &str) -> String {
    const INVALID: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let mut out: String = name
        .trim()
        .chars()
        .map(|c| if INVALID.contains(&c) { '_' } else { c })
        .collect();
    while out.ends_with('.') || out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Create `{parent}/{project_name}/` and scaffold `.archivist/` inside it.
pub fn create_project_folder(parent_dir: &str, project_name: &str) -> anyhow::Result<PathBuf> {
    let parent = resolve_project_dir(parent_dir)?;
    let folder_name = sanitize_folder_name(project_name);
    if folder_name.is_empty() {
        anyhow::bail!("project name is empty");
    }
    let project = parent.join(&folder_name);
    std::fs::create_dir_all(&project)?;
    ensure_scaffold(&project)?;
    Ok(project)
}

/// Remove `.archivist/` entirely and recreate an empty scaffold.
pub fn reset_archivist(project_dir: &Path) -> anyhow::Result<PathBuf> {
    let project = resolve_project_dir(project_dir.to_string_lossy().as_ref())?;
    let root = archivist_root(&project);
    if root.exists() {
        std::fs::remove_dir_all(&root)?;
    }
    ensure_scaffold(&project)
}

/// Create `.archivist/` and expected subdirectories if they do not exist yet.
pub fn ensure_scaffold(project_dir: &Path) -> anyhow::Result<PathBuf> {
    let project = resolve_project_dir(project_dir.to_string_lossy().as_ref())?;
    let root = archivist_root(&project);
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

    export::seed_scaffold_docs(&project)?;

    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn resolve_strips_trailing_archivist_dir() {
        let base = std::env::temp_dir().join(format!("archivist-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        let nested = base.join(ARCHIVIST_DIR);
        fs::create_dir_all(&nested).unwrap();

        let resolved = resolve_project_dir(nested.to_str().unwrap()).unwrap();
        assert_eq!(resolved, base);

        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn ensure_scaffold_does_not_nest_archivist() {
        let base = std::env::temp_dir().join(format!("archivist-scaffold-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();

        ensure_scaffold(&base).unwrap();
        assert!(base.join(ARCHIVIST_DIR).join("pdfs").is_dir());
        assert!(base.join(ARCHIVIST_DIR).join("db").join("README.md").is_file());
        assert!(base.join(ARCHIVIST_DIR).join("protocols").join("README.md").is_file());
        assert!(base
            .join(ARCHIVIST_DIR)
            .join("protocols")
            .join("versions")
            .join("manifest.json")
            .is_file());
        assert!(!base.join(ARCHIVIST_DIR).join(ARCHIVIST_DIR).exists());

        ensure_scaffold(&base.join(ARCHIVIST_DIR)).unwrap();
        assert!(!base.join(ARCHIVIST_DIR).join(ARCHIVIST_DIR).exists());

        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn create_project_folder_under_parent() {
        let parent = std::env::temp_dir().join(format!("archivist-parent-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&parent).unwrap();

        let project =
            create_project_folder(parent.to_str().unwrap(), "my-review").unwrap();
        assert_eq!(project, parent.join("my-review"));
        assert!(project.join(ARCHIVIST_DIR).join("pdfs").is_dir());

        fs::remove_dir_all(&parent).ok();
    }

    #[test]
    fn reset_archivist_clears_and_recreates_scaffold() {
        let base = std::env::temp_dir().join(format!("archivist-reset-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        ensure_scaffold(&base).unwrap();

        let marker = base.join(ARCHIVIST_DIR).join("pdfs").join("test.pdf");
        fs::write(&marker, b"%PDF").unwrap();

        reset_archivist(&base).unwrap();
        assert!(base.join(ARCHIVIST_DIR).join("pdfs").is_dir());
        assert!(!marker.exists());
        assert!(base.join(ARCHIVIST_DIR).join("manifest.json").exists());

        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn sanitize_folder_name_strips_invalid_chars() {
        assert_eq!(sanitize_folder_name("foo/bar"), "foo_bar");
        assert_eq!(sanitize_folder_name("  test.. "), "test");
    }
}
