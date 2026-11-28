//! Persistencia de la sesión: qué pestañas estaban abiertas y cuál era la
//! activa, para restaurarlas al volver a abrir GitLite (como Opera GX).
//! No es información sensible (solo URLs), así que se guarda en plano.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Serialize, Deserialize, Default)]
pub struct SavedSession {
    pub urls: Vec<String>,
    pub active_index: usize,
}

fn path(app_data: &Path) -> std::path::PathBuf {
    app_data.join("session.json")
}

pub fn load(app_data: &Path) -> Option<SavedSession> {
    let text = fs::read_to_string(path(app_data)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save(app_data: &Path, session: &SavedSession) {
    let _ = fs::create_dir_all(app_data);
    if let Ok(text) = serde_json::to_string(session) {
        let _ = fs::write(path(app_data), text);
    }
}

/// Lo que se muestra una sola vez, en una pestaña nueva, justo después de que
/// el autoupdater haya instalado una versión y reiniciado la app.
#[derive(Clone, Serialize, Deserialize)]
pub struct WhatsNew {
    pub version: String,
    pub notes: String,
}

fn whatsnew_path(app_data: &Path) -> std::path::PathBuf {
    app_data.join("whatsnew-pending.json")
}

pub fn stash_whatsnew(app_data: &Path, w: &WhatsNew) {
    let _ = fs::create_dir_all(app_data);
    if let Ok(text) = serde_json::to_string(w) {
        let _ = fs::write(whatsnew_path(app_data), text);
    }
}

/// Comprueba si hay un aviso pendiente, sin borrarlo (usado al arrancar para
/// decidir si abrir la pestaña de novedades).
pub fn has_pending_whatsnew(app_data: &Path) -> bool {
    whatsnew_path(app_data).exists()
}

/// Lee y borra el aviso pendiente (para que solo se muestre una vez).
pub fn take_whatsnew(app_data: &Path) -> Option<WhatsNew> {
    let p = whatsnew_path(app_data);
    let text = fs::read_to_string(&p).ok()?;
    let _ = fs::remove_file(&p);
    serde_json::from_str(&text).ok()
}
