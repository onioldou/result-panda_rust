//! Cœur de l'application « Composition – Résultats de classe » (CM1).
//! Modèle de données, calculs, sauvegarde, import de listes, exports, rendu du panda 3D.
pub mod calc;
pub mod export;
pub mod filetext;
pub mod importer;
pub mod ocr;
pub mod model;
pub mod panda;
pub mod text;

pub use calc::*;
pub use model::*;
