use archivist_storage::SqlitePool;
use std::sync::Mutex;

use crate::settings::AppSettings;

pub struct AppState {
    pub pool: Mutex<Option<SqlitePool>>,
    pub settings: Mutex<AppSettings>,
}

impl AppState {
    pub fn new(settings: AppSettings) -> Self {
        Self {
            pool: Mutex::new(None),
            settings: Mutex::new(settings),
        }
    }

    pub fn get_pool(&self) -> Result<SqlitePool, String> {
        self.pool
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "No project directory selected. Go to Settings and choose a directory.".to_string())
    }

    pub fn get_settings(&self) -> AppSettings {
        self.settings.lock().unwrap().clone()
    }
}
