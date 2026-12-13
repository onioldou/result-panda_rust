//! Exports : Excel (.xlsx), Word (.docx) et PDF (impression), à partir des mêmes données.
use crate::calc::*;
use crate::model::*;
use crate::text::*;

const FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSans.ttf");
const FONT_B: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf");

#[derive(Clone, Debug)]
pub struct RowData {
    pub n: usize,
    pub nom: String,
    pub sexe: String,
    pub abs: bool,
    pub notes: Vec<Option<f64>>,
    pub total: String,
    pub moy: String,
    pub rang: String,
    pub dec: String,
    pub admis: Option<bool>,
    pub total_v: Option<f64>,
    pub moy_v: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct SheetData {
    pub title: String,
    pub meta: Vec<(String, String)>,
    pub compo: String,
    pub date_fr: String,
    pub subjects: Vec<Subject>,
    pub sum_max: f64,
    pub moy_max: f64,
    pub rows: Vec<RowData>,
    pub rec: Vec<(String, String, String, String)>,
    pub maitre: String,
    pub directeur: String,
    pub classe: String,
}

pub fn date_fr(d: &str) -> String {
    let p: Vec<&str> = d.split('-').collect();
    if p.len() == 3 && p[0].len() == 4 {
        format!("{}/{}/{}", p[2], p[1], p[0])
    } else {
        d.to_string()
    }
}

pub fn sheet_data(st: &AppState, si: usize) -> SheetData {
    let sh = &st.sheets[si];
    let c = calc_sheet(st, sh);
    let mut rows = vec![];
    for (s, r) in sh.students.iter().zip(&c.rows) {
        if s.nom.trim().is_empty() {
            continue;
        }
        let ok = r.has && !s.abs;
        rows.push(RowData {
            n: rows.len() + 1,
            nom: s.nom.trim().to_string(),
            sexe: s.sexe.clone(),
            abs: s.abs,
            notes: s.notes.clone(),
            total: if s.abs { "ABS".into() } else if r.has { num_fr(r.total) } else { String::new() },
            moy: if ok { f2(r.moy) } else { String::new() },
            rang: if ok { rk(r.rang) } else { String::new() },
            dec: if s.abs { "Absent(e)".into() } else if ok { if r.admis { "Admis".into() } else { "Échec".into() } } else { String::new() },
            admis: if ok { Some(r.admis) } else { None },
            total_v: if ok { Some(r.total) } else { None },
            moy_v: if ok { Some((r.moy * 100.0).round() / 100.0) } else { None },
        });
    }
    let rc = recap(sh, &c);
    let lab = |k: &str, d: &str| st.meta.lab.get(k).cloned().unwrap_or_else(|| d.to_string());
    let eff = if st.meta.eff_manual {
        st.meta.effectif.as_ref().map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())).unwrap_or_default()
    } else {
        named(sh).to_string()
    };
    let m = &st.meta;
    let meta: Vec<(String, String)> = [
        (lab("drena", "DRENA"), m.drena.clone()),
        (lab("iepp", "IEPP"), m.iepp.clone()),
        (lab("ecole", "ÉCOLE"), m.ecole.clone()),
        (lab("secteur", "SECTEUR"), m.secteur.clone()),
        (lab("annee", "ANNÉE SCOLAIRE"), m.annee.clone()),
        (lab("classe", "CLASSE"), m.classe.clone()),
        (lab("eff", "EFFECTIF"), eff),
        (lab("conseiller", "CONSEILLER"), m.conseiller.clone()),
    ]
    .into_iter()
    .filter(|(_, v)| !v.trim().is_empty())
    .collect();
    SheetData {
        title: m.titre.clone().unwrap_or_else(|| "Composition – Résultats de classe".into()),
        meta,
        compo: sh.compo.clone(),
        date_fr: date_fr(&sh.date),
        subjects: sh.subjects.clone(),
        sum_max: c.sum_max,
        moy_max: c.moy_max,
        rows,
        rec: recap_lines(&rc),
        maitre: sh.sign.maitre.clone(),
        directeur: sh.sign.directeur.clone(),
        classe: m.classe.clone(),
    }
}

pub fn file_stem(st: &AppState, si: usize) -> String {
    let cl = safe_name(&st.meta.classe);
    let cl = if cl.is_empty() { "classe".into() } else { cl };
    let c = safe_name(&st.sheets[si].compo);
    format!("Composition-n{}-{}", if c.is_empty() { (si + 1).to_string() } else { c }, cl)
}

// =====================================================================
// EXCEL
// =====================================================================
pub fn build_xlsx(st: &AppState, idxs: &[usize]) -> Result<Vec<u8>, String> {
    use rust_xlsxwriter::*;
    let mut wb = Workbook::new();
    let title = Format::new().set_bold().set_font_size(14).set_align(FormatAlign::Center);
    let center = Format::new().set_align(FormatAlign::Center);
    let bold = Format::new().set_bold();
    let hdr = Format::new().set_bold().set_align(FormatAlign::Center).set_align(FormatAlign::VerticalCenter)
        .set_background_color(Color::RGB(0xEFE9E0)).set_border(FormatBorder::Thin).set_text_wrap();
    let cell = Format::new().set_border(FormatBorder::Thin);
    let cell_c = Format::new().set_border(FormatBorder::Thin).set_align(FormatAlign::Center);
    let num = Format::new().set_border(FormatBorder::Thin).set_align(FormatAlign::Center).set_num_format("0.##");
    let moy_f = Format::new().set_border(FormatBorder::Thin).set_align(FormatAlign::Center).set_num_format("0.00").set_bold();
    let ok_f = Format::new().set_border(FormatBorder::Thin).set_align(FormatAlign::Center).set_bold().set_font_color(Color::RGB(0x1B7F4C));
    let ko_f = Format::new().set_border(FormatBorder::Thin).set_align(FormatAlign::Center).set_bold().set_font_color(Color::RGB(0xB3261E));
    let girl = Format::new().set_border(FormatBorder::Thin).set_font_color(Color::RGB(0xC62828));
    let mut used = std::collections::HashSet::new();
    for &si in idxs {
        let d = sheet_data(st, si);
        let ws = wb.add_worksheet();
        let mut name: String = format!("Compo {}", d.compo).chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
        let mut k = 2;
        while !used.insert(name.to_lowercase()) {
            name = format!("{} ({})", name.chars().take(26).collect::<String>(), k);
            k += 1;
        }
        ws.set_name(&name).map_err(|e| e.to_string())?;
        let nsub = d.subjects.len();
        let last = (3 + nsub + 3) as u16; // N°, nom, sexe, matières…, total, moy, rang, décision
        let e = |r: std::result::Result<&mut Worksheet, XlsxError>| r.map(|_| ()).map_err(|e| e.to_string());
        e(ws.merge_range(0, 0, 0, last, &d.title, &title))?;
        let sub = if d.date_fr.is_empty() { format!("Composition n° {}", d.compo) } else { format!("Composition n° {} du {}", d.compo, d.date_fr) };
        e(ws.merge_range(1, 0, 1, last, &sub, &center))?;
        let mut r: u32 = 3;
        for (l, v) in &d.meta {
            e(ws.write_string_with_format(r, 0, &format!("{l} :"), &bold))?;
            e(ws.write_string(r, 2, v))?;
            r += 1;
        }
        r += 1;
        let hr = r;
        let heads: Vec<String> = ["N°".to_string(), "NOM ET PRÉNOMS".into(), "SEXE".into()]
            .into_iter()
            .chain(d.subjects.iter().map(|s| format!("{}\n/ {}", s.n, num_fr(s.max))))
            .chain([format!("TOTAL\n/ {}", num_fr(d.sum_max)), format!("MOY\n/ {}", num_fr(d.moy_max)), "RANG".into(), "DÉCISION".into()])
            .collect();
        for (c, h) in heads.iter().enumerate() {
            e(ws.write_string_with_format(hr, c as u16, h, &hdr))?;
        }
        ws.set_row_height(hr, 32).map_err(|e| e.to_string())?;
        r += 1;
        for row in &d.rows {
            e(ws.write_number_with_format(r, 0, row.n as f64, &cell_c))?;
            e(ws.write_string_with_format(r, 1, &row.nom, if row.sexe == "F" { &girl } else { &cell }))?;
            e(ws.write_string_with_format(r, 2, &row.sexe, &cell_c))?;
            for (j, n) in row.notes.iter().enumerate().take(nsub) {
                match n {
                    Some(v) if !row.abs => e(ws.write_number_with_format(r, 3 + j as u16, *v, &num))?,
                    _ => e(ws.write_blank(r, 3 + j as u16, &cell_c))?,
                }
            }
            let c0 = 3 + nsub as u16;
            if row.abs {
                e(ws.write_string_with_format(r, c0, "ABS", &cell_c))?;
            } else if let Some(t) = row.total_v {
                e(ws.write_number_with_format(r, c0, t, &num))?;
            } else {
                e(ws.write_blank(r, c0, &cell_c))?;
            }
            match row.moy_v {
                Some(m) => e(ws.write_number_with_format(r, c0 + 1, m, &moy_f))?,
                None => e(ws.write_blank(r, c0 + 1, &cell_c))?,
            }
            e(ws.write_string_with_format(r, c0 + 2, &row.rang, &cell_c))?;
            let f = match row.admis { Some(true) => &ok_f, Some(false) => &ko_f, None => &cell_c };
            e(ws.write_string_with_format(r, c0 + 3, &row.dec, f))?;
            r += 1;
        }
        r += 1;
        e(ws.write_string_with_format(r, 1, "TABLEAU RÉCAPITULATIF", &bold))?;
        r += 1;
        for (c, h) in ["", "Garçons", "Filles", "Total"].iter().enumerate() {
            e(ws.write_string_with_format(r, 1 + c as u16, *h, &hdr))?;
        }
        r += 1;
        for (l, a, b, t) in &d.rec {
            e(ws.write_string_with_format(r, 1, l, &cell))?;
            for (c, v) in [a, b, t].iter().enumerate() {
                e(ws.write_string_with_format(r, 2 + c as u16, v.as_str(), &cell_c))?;
            }
            r += 1;
        }
        r += 2;
        e(ws.write_string_with_format(r, 1, "LE MAÎTRE CHARGÉ DU COURS", &bold))?;
        e(ws.write_string_with_format(r, last - 2, "LE DIRECTEUR", &bold))?;
        r += 3;
        e(ws.write_string(r, 1, &d.maitre))?;
        e(ws.write_string(r, last - 2, &d.directeur))?;
        ws.set_column_width(0, 5).map_err(|e| e.to_string())?;
        ws.set_column_width(1, 32).map_err(|e| e.to_string())?;
        ws.set_column_width(2, 7).map_err(|e| e.to_string())?;
        for j in 0..nsub {
            ws.set_column_width(3 + j as u16, 9).map_err(|e| e.to_string())?;
        }
        for j in 0..4u16 {
            ws.set_column_width(3 + nsub as u16 + j, if j == 3 { 12 } else { 9 }).map_err(|e| e.to_string())?;
        }
        ws.set_landscape();
        ws.set_paper_size(9);
        ws.set_print_fit_to_pages(1, 0);
        ws.set_repeat_rows(hr, hr).map_err(|e| e.to_string())?;
        ws.set_freeze_panes(hr + 1, 2).map_err(|e| e.to_string())?;
    }
    wb.save_to_buffer().map_err(|e| e.to_string())
}

// =====================================================================
// WORD
// =====================================================================
pub fn build_docx(st: &AppState, si: usize) -> Result<Vec<u8>, String> {
    use docx_rs::*;
    let d = sheet_data(st, si);
    let nsub = d.subjects.len();
    let run = |t: &str, b: bool, sz: usize, color: Option<&str>| {
        let mut r = Run::new().add_text(t).size(sz).fonts(RunFonts::new().ascii("Arial").hi_ansi("Arial"));
        if b {
            r = r.bold();
        }
        if let Some(c) = color {
            r = r.color(c);
        }
        r
    };
    let para = |t: &str, b: bool, sz: usize, al: AlignmentType, color: Option<&str>| Paragraph::new().add_run(run(t, b, sz, color)).align(al);
    let total_w: usize = 15400; // A4 paysage, marges 0,6"
    let w_n = 500;
    let w_nom = 3200;
    let w_sexe = 800;
    let w_dec = 1100;
    let w_fix = w_n + w_nom + w_sexe + w_dec + 3 * 900;
    let w_sub = ((total_w.saturating_sub(w_fix)) / nsub.max(1)).clamp(700, 1500);
    let mut grid = vec![w_n, w_nom, w_sexe];
    grid.extend(std::iter::repeat(w_sub).take(nsub));
    grid.extend([900, 900, 900, w_dec]);
    let shade = |c: TableCell, fill: &str| c.shading(Shading::new().shd_type(ShdType::Clear).color("auto").fill(fill));
    let mut doc = Docx::new()
        .page_orient(PageOrientationType::Landscape)
        .page_size(16838, 11906)
        .page_margin(PageMargin::new().top(700).bottom(700).left(700).right(700));
    doc = doc.add_paragraph(para(&d.title, true, 32, AlignmentType::Center, None));
    let sub = if d.date_fr.is_empty() { format!("Composition n° {}", d.compo) } else { format!("Composition n° {} du {}", d.compo, d.date_fr) };
    doc = doc.add_paragraph(para(&sub, true, 24, AlignmentType::Center, None));
    // bloc d'en-tête administratif : 2 colonnes de paires
    if !d.meta.is_empty() {
        let half = d.meta.len().div_ceil(2);
        let mut rows = vec![];
        for i in 0..half {
            let mut cells = vec![];
            for k in [i, i + half] {
                if let Some((l, v)) = d.meta.get(k) {
                    cells.push(TableCell::new().width(1800, WidthType::Dxa).add_paragraph(para(&format!("{l} :"), true, 18, AlignmentType::Left, None)));
                    cells.push(TableCell::new().width(5200, WidthType::Dxa).add_paragraph(para(v, false, 18, AlignmentType::Left, None)));
                } else {
                    cells.push(TableCell::new().width(1800, WidthType::Dxa).add_paragraph(Paragraph::new()));
                    cells.push(TableCell::new().width(5200, WidthType::Dxa).add_paragraph(Paragraph::new()));
                }
            }
            rows.push(TableRow::new(cells));
        }
        doc = doc.add_paragraph(Paragraph::new());
        doc = doc.add_table(Table::new(rows).set_grid(vec![1800, 5200, 1800, 5200]).clear_all_border());
    }
    doc = doc.add_paragraph(Paragraph::new());
    // tableau principal
    let mut hrow = vec![
        shade(TableCell::new().add_paragraph(para("N°", true, 18, AlignmentType::Center, None)), "EFE9E0"),
        shade(TableCell::new().add_paragraph(para("NOM ET PRÉNOMS", true, 18, AlignmentType::Center, None)), "EFE9E0"),
        shade(TableCell::new().add_paragraph(para("SEXE", true, 18, AlignmentType::Center, None)), "EFE9E0"),
    ];
    for s in &d.subjects {
        hrow.push(shade(
            TableCell::new()
                .add_paragraph(para(&s.n, true, 18, AlignmentType::Center, None))
                .add_paragraph(para(&format!("/ {}", num_fr(s.max)), false, 14, AlignmentType::Center, None)),
            "EFE9E0",
        ));
    }
    for (t, t2) in [("TOTAL", format!("/ {}", num_fr(d.sum_max))), ("MOY", format!("/ {}", num_fr(d.moy_max))), ("RANG", String::new()), ("DÉCISION", String::new())] {
        let mut c = TableCell::new().add_paragraph(para(t, true, 18, AlignmentType::Center, None));
        if !t2.is_empty() {
            c = c.add_paragraph(para(&t2, false, 14, AlignmentType::Center, None));
        }
        hrow.push(shade(c, "EFE9E0"));
    }
    let mut rows = vec![TableRow::new(hrow).cant_split()];
    for r in &d.rows {
        let col = if r.sexe == "F" { Some("C62828") } else { None };
        let mut cells = vec![
            TableCell::new().add_paragraph(para(&r.n.to_string(), false, 18, AlignmentType::Center, None)),
            TableCell::new().add_paragraph(para(&r.nom, false, 18, AlignmentType::Left, col)),
            TableCell::new().add_paragraph(para(&r.sexe, false, 18, AlignmentType::Center, None)),
        ];
        for j in 0..nsub {
            let t = if r.abs { String::new() } else { r.notes.get(j).copied().flatten().map(num_fr).unwrap_or_default() };
            cells.push(TableCell::new().add_paragraph(para(&t, false, 18, AlignmentType::Center, None)));
        }
        let dc = match r.admis { Some(true) => Some("1B7F4C"), Some(false) => Some("B3261E"), None => None };
        cells.push(TableCell::new().add_paragraph(para(&r.total, true, 18, AlignmentType::Center, None)));
        cells.push(TableCell::new().add_paragraph(para(&r.moy, true, 18, AlignmentType::Center, dc)));
        cells.push(TableCell::new().add_paragraph(para(&r.rang, false, 18, AlignmentType::Center, None)));
        cells.push(TableCell::new().add_paragraph(para(&r.dec, true, 18, AlignmentType::Center, dc)));
        rows.push(TableRow::new(cells).cant_split());
    }
    doc = doc.add_table(Table::new(rows).set_grid(grid));
    // récapitulatif
    doc = doc.add_paragraph(Paragraph::new());
    doc = doc.add_paragraph(para("TABLEAU RÉCAPITULATIF", true, 22, AlignmentType::Center, None).keep_next(true));
    let mut rrows = vec![TableRow::new(
        ["", "Garçons", "Filles", "Total"].iter().map(|h| shade(TableCell::new().add_paragraph(para(h, true, 18, AlignmentType::Center, None)), "EFE9E0")).collect(),
    )
    .cant_split()];
    for (l, a, b, t) in &d.rec {
        rrows.push(
            TableRow::new(vec![
                TableCell::new().add_paragraph(para(l, true, 18, AlignmentType::Left, None)),
                TableCell::new().add_paragraph(para(a, false, 18, AlignmentType::Center, None)),
                TableCell::new().add_paragraph(para(b, false, 18, AlignmentType::Center, None)),
                TableCell::new().add_paragraph(para(t, false, 18, AlignmentType::Center, None)),
            ])
            .cant_split(),
        );
    }
    doc = doc.add_table(Table::new(rrows).set_grid(vec![2600, 1800, 1800, 1800]).align(TableAlignmentType::Center));
    // signatures
    doc = doc.add_paragraph(Paragraph::new());
    let sig = |t: &str, n: &str| {
        TableCell::new()
            .add_paragraph(para(t, true, 18, AlignmentType::Center, None).keep_next(true))
            .add_paragraph(Paragraph::new())
            .add_paragraph(Paragraph::new())
            .add_paragraph(para(n, false, 18, AlignmentType::Center, None))
    };
    doc = doc.add_table(
        Table::new(vec![TableRow::new(vec![sig("LE MAÎTRE CHARGÉ DU COURS", &d.maitre), sig("LE DIRECTEUR", &d.directeur)]).cant_split()])
            .set_grid(vec![7700, 7700])
            .clear_all_border(),
    );
    let mut buf = std::io::Cursor::new(Vec::new());
    doc.build().pack(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf.into_inner())
}

// =====================================================================
// PDF (impression)
// =====================================================================
struct Metrics {
    face: ttf_parser::Face<'static>,
}
impl Metrics {
    fn new(bytes: &'static [u8]) -> Metrics {
        Metrics { face: ttf_parser::Face::parse(bytes, 0).expect("police intégrée") }
    }
    /// largeur du texte en mm pour une taille en points
    fn width(&self, s: &str, pt: f32) -> f32 {
        let upm = self.face.units_per_em() as f32;
        let w: f32 = s
            .chars()
            .map(|c| self.face.glyph_index(c).and_then(|g| self.face.glyph_hor_advance(g)).unwrap_or((upm * 0.55) as u16) as f32)
            .sum();
        w / upm * pt * 0.3528
    }
    fn fit(&self, s: &str, pt: f32, max_mm: f32) -> String {
        if self.width(s, pt) <= max_mm {
            return s.to_string();
        }
        let mut t: String = s.to_string();
        while !t.is_empty() && self.width(&format!("{t}…"), pt) > max_mm {
            t.pop();
        }
        format!("{t}…")
    }
}

pub fn build_pdf(st: &AppState, si: usize) -> Result<Vec<u8>, String> {
    use printpdf::path::{PaintMode, WindingOrder};
    use printpdf::*;
    let d = sheet_data(st, si);
    let nsub = d.subjects.len();
    let landscape = nsub > 4;
    let (pw, ph) = if landscape { (297.0f32, 210.0f32) } else { (210.0, 297.0) };
    let margin = 10.0f32;
    let (doc, p1, l1) = PdfDocument::new(&d.title, Mm(pw), Mm(ph), "calque");
    let reg = doc.add_external_font(std::io::Cursor::new(FONT)).map_err(|e| e.to_string())?;
    let bld = doc.add_external_font(std::io::Cursor::new(FONT_B)).map_err(|e| e.to_string())?;
    let mr = Metrics::new(FONT);
    let mb = Metrics::new(FONT_B);
    let mut layer = doc.get_page(p1).get_layer(l1);
    let mut page_no = 1;
    let usable = pw - 2.0 * margin;
    // colonnes (mm)
    let w_n = 8.0;
    let w_sexe = 9.0;
    let w_tot = 15.0;
    let w_moy = 15.0;
    let w_rang = 15.0;
    let w_dec = 19.0;
    let w_sub = 14.0f32.min(((usable - (w_n + w_sexe + w_tot + w_moy + w_rang + w_dec + 40.0)) / nsub.max(1) as f32).max(9.0));
    let w_nom = (usable - (w_n + w_sexe + w_tot + w_moy + w_rang + w_dec + w_sub * nsub as f32)).max(30.0);
    let mut widths = vec![w_n, w_nom, w_sexe];
    widths.extend(std::iter::repeat(w_sub).take(nsub));
    widths.extend([w_tot, w_moy, w_rang, w_dec]);
    let table_w: f32 = widths.iter().sum();
    let x0 = margin + (usable - table_w) / 2.0;
    let row_h = 6.4f32;
    let head_h = 10.0f32;
    let black = Color::Rgb(Rgb::new(0.1, 0.1, 0.12, None));
    let red = Color::Rgb(Rgb::new(0.78, 0.16, 0.16, None));
    let green = Color::Rgb(Rgb::new(0.1, 0.5, 0.3, None));
    let ko = Color::Rgb(Rgb::new(0.7, 0.15, 0.12, None));
    let grey = Color::Rgb(Rgb::new(0.94, 0.91, 0.88, None));

    macro_rules! text {
        ($l:expr, $s:expr, $pt:expr, $x:expr, $y:expr, $font:expr, $col:expr) => {{
            $l.set_fill_color($col.clone());
            $l.use_text($s, $pt, Mm($x), Mm($y), $font);
        }};
    }
    let rect = |l: &PdfLayerReference, x: f32, y: f32, w: f32, h: f32, fill: Option<Color>| {
        if let Some(f) = fill {
            l.set_fill_color(f);
        }
        let pts = vec![
            (Point::new(Mm(x), Mm(y)), false),
            (Point::new(Mm(x + w), Mm(y)), false),
            (Point::new(Mm(x + w), Mm(y + h)), false),
            (Point::new(Mm(x), Mm(y + h)), false),
        ];
        l.set_outline_color(Color::Rgb(Rgb::new(0.35, 0.35, 0.38, None)));
        l.set_outline_thickness(0.3);
        l.add_polygon(Polygon { rings: vec![pts], mode: PaintMode::FillStroke, winding_order: WindingOrder::NonZero });
    };
    let center = |m: &Metrics, s: &str, pt: f32, x: f32, w: f32| x + (w - m.width(s, pt)) / 2.0;

    // ---- en-tête de page 1 ----
    let mut y = ph - margin - 5.0;
    let tx = center(&mb, &d.title, 15.0, margin, usable);
    text!(layer, &d.title, 15.0, tx, y, &bld, black);
    y -= 7.0;
    let sub = if d.date_fr.is_empty() { format!("Composition n° {}", d.compo) } else { format!("Composition n° {} du {}", d.compo, d.date_fr) };
    let tx = center(&mb, &sub, 11.0, margin, usable);
    text!(layer, &sub, 11.0, tx, y, &bld, black);
    y -= 6.0;
    let half = d.meta.len().div_ceil(2);
    for i in 0..half {
        for (col, k) in [(0usize, i), (1, i + half)] {
            if let Some((l, v)) = d.meta.get(k) {
                let x = margin + col as f32 * usable / 2.0;
                let lt = format!("{l} :");
                text!(layer, &lt, 8.5, x, y, &bld, black);
                let off = mb.width(&lt, 8.5) + 2.0;
                let vv = mr.fit(v, 8.5, usable / 2.0 - off - 3.0);
                text!(layer, &vv, 8.5, x + off, y, &reg, black);
            }
        }
        y -= 4.6;
    }
    y -= 3.0;

    let draw_head = |layer: &PdfLayerReference, y: f32| {
        let mut x = x0;
        for (i, w) in widths.iter().enumerate() {
            rect(layer, x, y - head_h, *w, head_h, Some(grey.clone()));
            let (t1, t2): (String, String) = if i == 0 {
                ("N°".into(), String::new())
            } else if i == 1 {
                ("NOM ET PRÉNOMS".into(), String::new())
            } else if i == 2 {
                ("SEXE".into(), String::new())
            } else if i < 3 + nsub {
                let s = &d.subjects[i - 3];
                (s.n.clone(), format!("/ {}", num_fr(s.max)))
            } else {
                match i - 3 - nsub {
                    0 => ("TOTAL".into(), format!("/ {}", num_fr(d.sum_max))),
                    1 => ("MOY".into(), format!("/ {}", num_fr(d.moy_max))),
                    2 => ("RANG".into(), String::new()),
                    _ => ("DÉCISION".into(), String::new()),
                }
            };
            let t1 = mb.fit(&t1, 7.5, *w - 1.2);
            let ty = if t2.is_empty() { y - head_h / 2.0 - 1.1 } else { y - 4.0 };
            text!(layer, &t1, 7.5, center(&mb, &t1, 7.5, x, *w), ty, &bld, black);
            if !t2.is_empty() {
                text!(layer, &t2, 6.5, center(&mr, &t2, 6.5, x, *w), y - 8.0, &reg, black);
            }
            x += *w;
        }
    };
    draw_head(&layer, y);
    y -= head_h;
    let bottom = margin + 8.0;
    for r in &d.rows {
        if y - row_h < bottom {
            let (np, nl) = doc.add_page(Mm(pw), Mm(ph), "calque");
            layer = doc.get_page(np).get_layer(nl);
            page_no += 1;
            y = ph - margin - 4.0;
            draw_head(&layer, y);
            y -= head_h;
        }
        let mut x = x0;
        let name_col = if r.sexe == "F" { red.clone() } else { black.clone() };
        let dec_col = match r.admis { Some(true) => green.clone(), Some(false) => ko.clone(), None => black.clone() };
        let mut cells: Vec<(String, bool, Color, bool)> = vec![
            (r.n.to_string(), false, black.clone(), true),
            (r.nom.clone(), false, name_col, false),
            (r.sexe.clone(), false, black.clone(), true),
        ];
        for j in 0..nsub {
            let t = if r.abs { String::new() } else { r.notes.get(j).copied().flatten().map(num_fr).unwrap_or_default() };
            cells.push((t, false, black.clone(), true));
        }
        cells.push((r.total.clone(), true, black.clone(), true));
        cells.push((r.moy.clone(), true, dec_col.clone(), true));
        cells.push((r.rang.clone(), false, black.clone(), true));
        cells.push((r.dec.clone(), true, dec_col, true));
        for (i, (t, b, col, c)) in cells.iter().enumerate() {
            let w = widths[i];
            rect(&layer, x, y - row_h, w, row_h, if r.abs { Some(Color::Rgb(Rgb::new(0.97, 0.97, 0.97, None))) } else { Some(Color::Rgb(Rgb::new(1., 1., 1., None))) });
            let m = if *b { &mb } else { &mr };
            let tt = m.fit(t, 8.0, w - 1.6);
            let tx = if *c { center(m, &tt, 8.0, x, w) } else { x + 1.2 };
            text!(layer, &tt, 8.0, tx, y - row_h + 2.0, if *b { &bld } else { &reg }, col);
            x += w;
        }
        y -= row_h;
    }
    // ---- récapitulatif ----
    let need = 7.0 * 5.6 + 40.0;
    if y - need < margin {
        let (np, nl) = doc.add_page(Mm(pw), Mm(ph), "calque");
        layer = doc.get_page(np).get_layer(nl);
        page_no += 1;
        y = ph - margin - 4.0;
    }
    y -= 9.0;
    let t = "TABLEAU RÉCAPITULATIF";
    text!(layer, t, 10.0, center(&mb, t, 10.0, margin, usable), y, &bld, black);
    y -= 3.0;
    let rw = [46.0f32, 28.0, 28.0, 28.0];
    let rx0 = margin + (usable - rw.iter().sum::<f32>()) / 2.0;
    let mut lines: Vec<[String; 4]> = vec![["".into(), "Garçons".into(), "Filles".into(), "Total".into()]];
    for (l, a, b, c) in &d.rec {
        lines.push([l.clone(), a.clone(), b.clone(), c.clone()]);
    }
    for (ri, ln) in lines.iter().enumerate() {
        let mut x = rx0;
        for (ci, t) in ln.iter().enumerate() {
            rect(&layer, x, y - 5.6, rw[ci], 5.6, if ri == 0 { Some(grey.clone()) } else { Some(Color::Rgb(Rgb::new(1., 1., 1., None))) });
            let m = if ri == 0 || ci == 0 { &mb } else { &mr };
            let f = if ri == 0 || ci == 0 { &bld } else { &reg };
            let tx = if ci == 0 { x + 1.5 } else { center(m, t, 8.0, x, rw[ci]) };
            text!(layer, t, 8.0, tx, y - 4.0, f, black);
            x += rw[ci];
        }
        y -= 5.6;
    }
    // ---- signatures ----
    y -= 12.0;
    for (i, (t, n)) in [("LE MAÎTRE CHARGÉ DU COURS", &d.maitre), ("LE DIRECTEUR", &d.directeur)].iter().enumerate() {
        let cx = margin + usable * (0.25 + 0.5 * i as f32);
        let hw = mb.width(t, 9.0);
        text!(layer, *t, 9.0, cx - hw / 2.0, y, &bld, black);
        let nw = mr.width(n, 9.0);
        text!(layer, n.as_str(), 9.0, cx - nw / 2.0, y - 18.0, &reg, black);
    }
    // pied de page
    let foot = format!("Composition n° {} — page {} ", d.compo, page_no);
    let _ = foot; // (numérotation discrète possible)
    doc.save_to_bytes().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_skips_blank_names() {
        let mut st = AppState::new_default();
        st.sheets[0].add_students(3);
        let d = sheet_data(&st, 0);
        assert_eq!(d.rows.len(), 11);
        assert_eq!(d.rows[0].rang, "1er");
        assert_eq!(d.meta[0].0, "DRENA");
        assert_eq!(date_fr("2026-03-15"), "15/03/2026");
    }

    #[test]
    fn xlsx_docx_pdf_are_valid_files() {
        let st = AppState::new_default();
        let x = build_xlsx(&st, &[0]).unwrap();
        assert_eq!(&x[..2], b"PK");
        let w = build_docx(&st, 0).unwrap();
        assert_eq!(&w[..2], b"PK");
        let p = build_pdf(&st, 0).unwrap();
        assert_eq!(&p[..4], b"%PDF");
        std::fs::write("/tmp/compo_test.xlsx", x).unwrap();
        std::fs::write("/tmp/compo_test.docx", w).unwrap();
        std::fs::write("/tmp/compo_test.pdf", p).unwrap();
    }

    #[test]
    fn many_rows_paginate() {
        let mut st = AppState::new_default();
        st.sheets[0].add_students(60);
        for (i, s) in st.sheets[0].students.iter_mut().enumerate().skip(11) {
            s.nom = format!("ELEVE NUMERO {i}");
            s.notes = vec![Some((i % 20) as f64), Some(10.), Some(5.), Some(20.)];
        }
        let p = build_pdf(&st, 0).unwrap();
        std::fs::write("/tmp/compo_many.pdf", p).unwrap();
    }
}
