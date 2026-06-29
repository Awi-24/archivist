use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub project_dir: String,
    pub pdf_dir: String,
    pub log_dir: String,
    pub unpaywall_email: String,

    pub t1_provider: String,
    pub t1_url: String,
    pub t1_model: String,

    pub t2_provider: String,
    pub t2_url: String,
    pub t2_model: String,

    pub t3_provider: String,
    pub t3_url: String,
    pub t3_model: String,

    pub embed_provider: String,
    pub embed_url: String,
    pub embed_model: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        let home = dirs_next().unwrap_or_else(|| PathBuf::from("."));
        let project_dir = home.join("archivist-reviews").to_string_lossy().to_string();
        Self {
            pdf_dir: format!("{}/pdfs", project_dir),
            log_dir: format!("{}/logs", project_dir),
            project_dir,
            unpaywall_email: String::new(),
            t1_provider: "openai".into(),
            t1_url: "http://localhost:1234".into(),
            t1_model: String::new(),
            t2_provider: "openai".into(),
            t2_url: "http://localhost:1234".into(),
            t2_model: String::new(),
            t3_provider: "openai".into(),
            t3_url: "http://localhost:1234".into(),
            t3_model: String::new(),
            embed_provider: "ollama".into(),
            embed_url: "http://localhost:11434".into(),
            embed_model: "nomic-embed-text".into(),
        }
    }
}

fn dirs_next() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(PathBuf::from)
        .or_else(|| std::env::var("USERPROFILE").ok().map(PathBuf::from))
}

impl AppSettings {
    pub fn settings_path(project_dir: &str) -> PathBuf {
        Path::new(project_dir).join("archivist-settings.json")
    }

    pub fn db_path(&self) -> String {
        format!("{}/archivist.db", self.project_dir)
    }

    pub fn load_from(project_dir: &str) -> Self {
        let path = Self::settings_path(project_dir);
        if let Ok(data) = std::fs::read_to_string(&path) {
            if let Ok(s) = serde_json::from_str::<AppSettings>(&data) {
                return s;
            }
        }
        let mut s = AppSettings::default();
        s.project_dir = project_dir.to_string();
        s.pdf_dir = format!("{}/pdfs", project_dir);
        s.log_dir = format!("{}/logs", project_dir);
        s
    }

    pub fn save(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(&self.project_dir)?;
        let path = Self::settings_path(&self.project_dir);
        let data = serde_json::to_string_pretty(self)?;
        std::fs::write(path, data)?;
        Ok(())
    }
}
