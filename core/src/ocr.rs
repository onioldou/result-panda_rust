//! Reconnaissance de texte (OCR) 100 % locale, en Rust pur (`ocrs`).
//! Les deux petits modèles (~10 Mo) sont téléchargés une seule fois par l'application,
//! puis tout fonctionne hors ligne.
//! Compilé seulement avec la fonctionnalité `ocr`.

pub const DETECTION_URL: &str = "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.rten";
pub const RECOGNITION_URL: &str = "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.rten";
pub const DETECTION_FILE: &str = "text-detection.rten";
pub const RECOGNITION_FILE: &str = "text-recognition.rten";

#[cfg(feature = "ocr")]
pub struct Ocr {
    engine: ocrs::OcrEngine,
}

#[cfg(feature = "ocr")]
impl Ocr {
    /// Charge les modèles depuis `dir`.
    pub fn load(dir: &std::path::Path) -> Result<Ocr, String> {
        let det = rten::Model::load_file(dir.join(DETECTION_FILE)).map_err(|e| format!("modèle de détection : {e}"))?;
        let rec = rten::Model::load_file(dir.join(RECOGNITION_FILE)).map_err(|e| format!("modèle de reconnaissance : {e}"))?;
        let engine = ocrs::OcrEngine::new(ocrs::OcrEngineParams { detection_model: Some(det), recognition_model: Some(rec), ..Default::default() })
            .map_err(|e| e.to_string())?;
        Ok(Ocr { engine })
    }

    pub fn models_present(dir: &std::path::Path) -> bool {
        dir.join(DETECTION_FILE).exists() && dir.join(RECOGNITION_FILE).exists()
    }

    /// Texte d'une image (JPEG/PNG), une ligne par ligne de texte.
    pub fn read_image(&self, bytes: &[u8]) -> Result<String, String> {
        let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
        // limite la taille pour rester rapide sur téléphone
        let img = if img.width().max(img.height()) > 2600 { img.resize(2600, 2600, image::imageops::FilterType::Triangle) } else { img };
        let rgb = img.into_rgb8();
        let src = ocrs::ImageSource::from_bytes(rgb.as_raw(), rgb.dimensions()).map_err(|e| e.to_string())?;
        let input = self.engine.prepare_input(src).map_err(|e| e.to_string())?;
        let words = self.engine.detect_words(&input).map_err(|e| e.to_string())?;
        let lines = self.engine.find_text_lines(&input, &words);
        let texts = self.engine.recognize_text(&input, &lines).map_err(|e| e.to_string())?;
        let mut out = String::new();
        for l in texts.iter().flatten() {
            let s = l.to_string();
            if s.trim().len() > 1 {
                out.push_str(&s);
                out.push('\n');
            }
        }
        Ok(out)
    }
}

/// Sans la fonctionnalité `ocr`, l'import par photo n'est pas disponible.
#[cfg(not(feature = "ocr"))]
pub struct Ocr;
#[cfg(not(feature = "ocr"))]
impl Ocr {
    pub fn load(_dir: &std::path::Path) -> Result<Ocr, String> {
        Err("OCR non compilé dans cette version.".into())
    }
    pub fn models_present(_dir: &std::path::Path) -> bool {
        false
    }
    pub fn read_image(&self, _bytes: &[u8]) -> Result<String, String> {
        Err("OCR non compilé dans cette version.".into())
    }
}
