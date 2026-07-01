use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::oneshot;

use crate::storage::DbPool;

pub struct AskUserRegistry(pub Mutex<HashMap<String, oneshot::Sender<String>>>);

impl AskUserRegistry {
    pub fn new() -> Self {
        Self(Mutex::new(HashMap::new()))
    }

    pub fn register(&self, turn_id: String, tx: oneshot::Sender<String>) {
        self.0.lock().unwrap().insert(turn_id, tx);
    }

    pub fn resolve(&self, turn_id: &str, answer: String) -> bool {
        if let Some(tx) = self.0.lock().unwrap().remove(turn_id) {
            let _ = tx.send(answer);
            true
        } else {
            false
        }
    }
}

pub struct AppState {
    pub db: DbPool,
    pub ask_user: AskUserRegistry,
}
