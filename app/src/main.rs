#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]
fn main() {
    if let Err(e) = compo_app::run() {
        eprintln!("Erreur : {e}");
    }
}
