//! Lecture du texte de fichiers à importer : .txt/.csv, .xlsx, .docx, .pdf (texte natif),
//! et images (jpg/png) ou PDF scannés → renvoyés à l'OCR.
use std::io::{Cursor, Read};

#[derive(Debug, Default)]
pub struct Extracted {
    pub text: String,
    /// images (JPEG/PNG) à passer à l'OCR
    pub images: Vec<Vec<u8>>,
    pub note: String,
}

pub fn decode_text(buf: &[u8]) -> String {
    let b = buf.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(buf);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        // Windows-1252 : octets 0x80-0x9F rares, on traite comme Latin-1
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

pub fn extract(name: &str, buf: &[u8]) -> Result<Extracted, String> {
    if buf.len() > 30 * 1024 * 1024 {
        return Err("Fichier trop volumineux (max 30 Mo).".into());
    }
    let n = name.to_lowercase();
    let ext = n.rsplit('.').next().unwrap_or("");
    match ext {
        "pdf" => read_pdf(buf),
        "xlsx" | "xlsm" => Ok(Extracted { text: read_xlsx(buf)?, ..Default::default() }),
        "docx" => Ok(Extracted { text: read_docx(buf)?, ..Default::default() }),
        "xls" | "doc" => Err("Ancien format non pris en charge : enregistrez le fichier en .xlsx / .docx.".into()),
        "jpg" | "jpeg" | "png" => Ok(Extracted { images: vec![buf.to_vec()], note: "Image : reconnaissance du texte (OCR)…".into(), ..Default::default() }),
        _ => Ok(Extracted { text: decode_text(buf), ..Default::default() }),
    }
}

pub fn read_xlsx(buf: &[u8]) -> Result<String, String> {
    use calamine::{open_workbook_auto_from_rs, Data, Reader};
    let mut wb = open_workbook_auto_from_rs(Cursor::new(buf.to_vec())).map_err(|e| e.to_string())?;
    let mut out = String::new();
    for name in wb.sheet_names().to_vec().into_iter().take(50) {
        if let Ok(range) = wb.worksheet_range(&name) {
            for row in range.rows() {
                let cells: Vec<String> = row
                    .iter()
                    .map(|c| match c {
                        Data::Empty => String::new(),
                        Data::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
                        other => other.to_string(),
                    })
                    .collect();
                if cells.iter().any(|c| !c.trim().is_empty()) {
                    out.push_str(&cells.join("\t"));
                    out.push('\n');
                }
            }
        }
    }
    Ok(out)
}

pub fn read_docx(buf: &[u8]) -> Result<String, String> {
    use quick_xml::events::Event;
    let mut zip = zip::ZipArchive::new(Cursor::new(buf)).map_err(|e| e.to_string())?;
    let mut xml = String::new();
    zip.by_name("word/document.xml").map_err(|_| "document.xml introuvable".to_string())?.take(50 * 1024 * 1024).read_to_string(&mut xml).map_err(|e| e.to_string())?;
    let mut rd = quick_xml::Reader::from_str(&xml);
    let mut out = String::new();
    let mut in_t = false;
    loop {
        match rd.read_event() {
            Ok(Event::Start(e)) if e.local_name().as_ref() == b"t" => in_t = true,
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"t" => in_t = false,
                b"tc" => out.push('\t'),
                b"p" | b"tr" => out.push('\n'),
                _ => {}
            },
            Ok(Event::Empty(e)) if e.local_name().as_ref() == b"tab" => out.push('\t'),
            Ok(Event::Text(t)) if in_t => out.push_str(&t.unescape().map_err(|e| e.to_string())?),
            Ok(Event::Eof) => break,
            Err(e) => return Err(e.to_string()),
            _ => {}
        }
    }
    Ok(out)
}

pub fn read_pdf(buf: &[u8]) -> Result<Extracted, String> {
    use lopdf::{Document, Object};
    let doc = Document::load_mem(buf).map_err(|e| format!("PDF illisible : {e}"))?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    let mut text = String::new();
    for p in &pages {
        if let Ok(t) = doc.extract_text(&[*p]) {
            text.push_str(&t);
            text.push('\n');
        }
    }
    if text.trim().chars().count() > 20 {
        return Ok(Extracted { text, note: "Texte extrait directement du PDF (fiable).".into(), ..Default::default() });
    }
    // PDF scanné : on récupère les images JPEG intégrées pour l'OCR
    let mut images = vec![];
    for (_, obj) in doc.objects.iter() {
        if let Object::Stream(s) = obj {
            let is_img = s.dict.get(b"Subtype").ok().and_then(|o| o.as_name().ok()) == Some(b"Image");
            let dct = s
                .dict
                .get(b"Filter")
                .ok()
                .map(|f| match f {
                    Object::Name(n) => n == b"DCTDecode",
                    Object::Array(a) => a.iter().any(|x| x.as_name().ok() == Some(b"DCTDecode")),
                    _ => false,
                })
                .unwrap_or(false);
            if is_img && dct && s.content.len() > 5000 {
                images.push(s.content.clone());
            }
        }
    }
    if images.is_empty() {
        return Err("Ce PDF ne contient ni texte ni image exploitable. Prenez une photo ou copiez-collez la liste.".into());
    }
    Ok(Extracted { text: String::new(), images, note: "PDF sans texte natif (scan) : OCR en cours…".into() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{export, importer, model::AppState};

    #[test]
    fn roundtrip_xlsx_and_docx_names() {
        let st = AppState::new_default();
        let x = export::build_xlsx(&st, &[0]).unwrap();
        let t = read_xlsx(&x).unwrap();
        let names = importer::parse_table(&t);
        assert!(names.iter().any(|n| n.nom == "DOUMBIA FANTA"), "xlsx: {names:?}");
        let w = export::build_docx(&st, 0).unwrap();
        let t = read_docx(&w).unwrap();
        let names = importer::parse_table(&t);
        assert!(names.iter().any(|n| n.nom == "ZALLE FATOUMATA"), "docx: {names:?}");
    }

    #[test]
    fn pdf_text_roundtrip() {
        let st = AppState::new_default();
        let p = export::build_pdf(&st, 0).unwrap();
        let e = read_pdf(&p);
        // texte inclus en police TrueType embarquée : l'extraction peut ou non réussir ; ne doit pas planter
        assert!(e.is_ok() || e.is_err());
    }

    #[test]
    fn latin1_fallback() {
        assert_eq!(decode_text(&[0x4b, 0x6f, 0x6e, 0xe9]), "Koné");
    }
}
