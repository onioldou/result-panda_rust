//! Application « Composition – Résultats de classe » (CM1) — interface Slint, logique Rust.
//! Même code pour ordinateur (Windows / Linux / macOS) et Android.
slint::include_modules!();

mod app;
pub use app::{build_app, data_dir_override, AppHandle};

use std::path::PathBuf;
use std::sync::OnceLock;

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Dossier de données de l'application (état, réglages, modèles OCR, exports Android).
pub fn data_dir() -> PathBuf {
    if let Some(d) = DATA_DIR.get() {
        return d.clone();
    }
    if let Ok(p) = std::env::var("COMPO_DATA") {
        return PathBuf::from(p);
    }
    #[cfg(feature = "desktop")]
    {
        if let Some(d) = dirs::data_dir() {
            return d.join("composition-cm1");
        }
    }
    PathBuf::from("composition-cm1-data")
}

pub fn set_data_dir(p: PathBuf) {
    let _ = DATA_DIR.set(p);
}

/// Lance l'application (bloque jusqu'à la fermeture de la fenêtre).
pub fn run() -> Result<(), slint::PlatformError> {
    let (ui, _app) = build_app()?;
    ui.run()
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app.clone()).unwrap();
    if let Some(p) = app.external_data_path().or_else(|| app.internal_data_path()) {
        set_data_dir(p);
    }
    run().unwrap();
}
