use serde::{Deserialize, Serialize};
use chrono::Local;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Note {
    pub id: u32,
    pub text: String,
    pub created_at: String,
}

impl Note {
    pub fn new(id: u32, text: String) -> Self {
        Self {
            id,
            text,
            created_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        }
    }
}
