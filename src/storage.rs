use std::fs;
use std::path::PathBuf;
use dirs::home_dir;
use serde_json;
use crate::note::Note;

const FILE_NAME: &str = ".sidekick/notes.json";

pub fn notes_file_path() -> PathBuf {
    let mut path = home_dir().expect("Не удалось найти домашнюю папку");
    path.push(FILE_NAME);
    path
}

pub fn load_notes() -> Vec<Note> {
    let path = notes_file_path();
    if !path.exists() {
        return vec![];
    }
    let data = fs::read_to_string(&path).unwrap_or_default();
    serde_json::from_str(&data).unwrap_or_else(|_| vec![])
}

pub fn save_notes(notes: &[Note]) {
    let path = notes_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("Не удалось создать директорию");
    }
    let data = serde_json::to_string_pretty(notes).expect("Не удалось сериализовать заметки");
    fs::write(path, data).expect("Не удалось сохранить заметки");
}
