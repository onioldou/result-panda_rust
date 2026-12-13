//! Logique de l'application : relie l'interface Slint au noyau `compo_core`.
use crate::{data_dir, MainWindow};
use compo_core::calc::*;
use compo_core::export;
use compo_core::filetext;
use compo_core::importer::{self, ImportedName};
use compo_core::model::*;
use compo_core::ocr::Ocr;
use compo_core::panda::{self, Event, Mascot};
use compo_core::text::*;
use slint::{ComponentHandle, Model, ModelRc, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

pub type AppHandle = Rc<RefCell<App>>;

pub fn data_dir_override() -> PathBuf {
    data_dir()
}

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}
fn strs(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::from(Rc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>())))
}
fn bools(v: Vec<bool>) -> ModelRc<bool> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

struct QField {
    text: String,
    sel: Option<usize>,
}

struct ImportState {
    names: Vec<ImportedName>,
    checked: Vec<bool>,
    edited: Vec<String>,
}

pub struct App {
    pub st: AppState,
    ui: slint::Weak<MainWindow>,
    dir: PathBuf,
    mascot: Mascot,
    rows: Rc<VecModel<crate::RowEdit>>,
    calc: Rc<VecModel<crate::RowCalc>>,
    custom_subjects: Vec<Subject>,
    q: Vec<QField>,
    imp: ImportState,
    pending_restore: Option<AppState>,
    save_timer: Timer,
    toast_timer: Timer,
    last_backup: String,
    tour_i: i32,
    dirty: bool,
    ocr: Option<Rc<Ocr>>,
}

// ---------------------------------------------------------------------
// démarrage
// ---------------------------------------------------------------------
pub fn build_app() -> Result<(MainWindow, AppHandle), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut st = std::fs::read_to_string(dir.join("state.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<AppState>(&t).ok())
        .unwrap_or_else(AppState::new_default);
    st.sanitize();
    let custom: Vec<Subject> = std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| serde_json::from_value(v.get("custom_subjects")?.clone()).ok())
        .unwrap_or_default();
    let last_backup = std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("last_backup").and_then(|x| x.as_str().map(|s| s.to_string())))
        .unwrap_or_default();
    use chrono::Timelike;
    let hour = chrono::Local::now().hour();
    let app = Rc::new(RefCell::new(App {
        st,
        ui: ui.as_weak(),
        dir,
        mascot: Mascot::new(chrono::Local::now().timestamp() as u64 | 1, hour),
        rows: Rc::new(VecModel::default()),
        calc: Rc::new(VecModel::default()),
        custom_subjects: custom,
        q: vec![QField { text: String::new(), sel: None }, QField { text: String::new(), sel: None }],
        imp: ImportState { names: vec![], checked: vec![], edited: vec![] },
        pending_restore: None,
        save_timer: Timer::default(),
        toast_timer: Timer::default(),
        last_backup,
        tour_i: -1,
        dirty: false,
        ocr: None,
    }));
    {
        let a = app.borrow();
        ui.set_rows(ModelRc::from(a.rows.clone()));
        ui.set_calc(ModelRc::from(a.calc.clone()));
    }
    wire(&ui, &app);
    app.borrow_mut().refresh_all();
    app.borrow().refresh_backup_info();
    // panda : ~20 images/s
    let timer = Timer::default();
    {
        let app = app.clone();
        timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
            if let Ok(mut a) = app.try_borrow_mut() {
                a.tick_panda(0.05);
            }
        });
    }
    std::mem::forget(timer);
    // première visite : guide
    if !app.borrow().dir.join("tour_done").exists() {
        let weak = ui.as_weak();
        let app2 = app.clone();
        Timer::single_shot(Duration::from_millis(600), move || {
            if let Some(ui) = weak.upgrade() {
                app2.borrow_mut().tour_i = -1;
                ui.set_tour_open(true);
                app2.borrow_mut().tour_step(&ui, 1);
            }
        });
    }
    Ok((ui, app))
}

// ---------------------------------------------------------------------
// câblage des callbacks
// ---------------------------------------------------------------------
macro_rules! cb {
    ($ui:expr, $app:expr, $set:ident, |$a:ident, $ui2:ident $(, $p:ident)* $(,)?| $body:block) => {{
        let app = $app.clone();
        let weak = $ui.as_weak();
        $ui.$set(move |$($p),*| {
            if let Some($ui2) = weak.upgrade() {
                if let Ok(mut $a) = app.try_borrow_mut() {
                    $a.mascot.event(Event::Activity);
                    $body
                }
            }
        });
    }};
}

fn wire(ui: &MainWindow, app: &AppHandle) {
    cb!(ui, app, on_nom_edited, |a, _u, i, t| {
        let cur = a.st.cur;
        if let Some(s) = a.st.sheets[cur].students.get_mut(i as usize) {
            s.nom = clean_text(t.as_str(), 120);
        }
        a.touch();
    });
    cb!(ui, app, on_note_edited, |a, _u, i, j, t| {
        let cur = a.st.cur;
        if let Some(s) = a.st.sheets[cur].students.get_mut(i as usize) {
            if let Some(n) = s.notes.get_mut(j as usize) {
                *n = parse_num(t.as_str()).map(|v| v.clamp(0.0, 1000.0));
            }
        }
        a.refresh_calc();
        a.touch();
    });
    cb!(ui, app, on_sexe_toggle, |a, _u, i| {
        let cur = a.st.cur;
        if let Some(s) = a.st.sheets[cur].students.get_mut(i as usize) {
            s.sexe = if s.sexe == "M" { "F".into() } else { "M".into() };
        }
        a.update_row(i as usize);
        a.refresh_calc();
        a.touch();
    });
    cb!(ui, app, on_abs_toggle, |a, _u, i| {
        let cur = a.st.cur;
        if let Some(s) = a.st.sheets[cur].students.get_mut(i as usize) {
            s.abs = !s.abs;
        }
        a.update_row(i as usize);
        a.refresh_calc();
        a.touch();
    });
    cb!(ui, app, on_delete_row, |a, _u, i| {
        let cur = a.st.cur;
        let sh = &mut a.st.sheets[cur];
        if (i as usize) < sh.students.len() {
            sh.students.remove(i as usize);
        }
        a.refresh_rows();
        a.touch();
    });
    cb!(ui, app, on_subj_name_edited, |a, _u, j, t| {
        let cur = a.st.cur;
        if let Some(m) = a.st.sheets[cur].subjects.get_mut(j as usize) {
            m.n = clean_text(t.as_str(), 40);
        }
        a.touch();
    });
    cb!(ui, app, on_subj_max_edited, |a, _u, j, t| {
        let cur = a.st.cur;
        if let Some(m) = a.st.sheets[cur].subjects.get_mut(j as usize) {
            m.max = parse_num(t.as_str()).unwrap_or(0.0).clamp(0.0, 1000.0);
        }
        a.refresh_calc();
        a.touch();
    });
    cb!(ui, app, on_moymax_edited, |a, u, t| {
        if let Some(v) = parse_num(t.as_str()) {
            a.st.set_moy_max(v);
            u.set_seuil(ss(num_fr(a.st.meta.seuil)));
        }
        a.refresh_calc();
        a.touch();
    });
    cb!(ui, app, on_seuil_edited, |a, _u, t| {
        if let Some(v) = parse_num(t.as_str()) {
            a.st.meta.seuil = v.clamp(0.0, a.st.meta.moy_max);
        }
        a.refresh_calc();
        a.touch();
    });
    cb!(ui, app, on_compo_edited, |a, _u, t| {
        let cur = a.st.cur;
        a.st.sheets[cur].compo = clean_text(t.as_str(), 10);
        a.refresh_tabs();
        a.touch();
    });
    cb!(ui, app, on_date_edited, |a, _u, t| {
        let cur = a.st.cur;
        let txt = t.trim().to_string();
        if txt.is_empty() {
            a.st.sheets[cur].date.clear();
        } else if let Some(iso) = date_to_iso(&txt) {
            a.st.sheets[cur].date = iso;
        }
        a.touch();
    });
    cb!(ui, app, on_select_sheet, |a, _u, i| {
        a.st.cur = (i as usize).min(a.st.sheets.len() - 1);
        a.refresh_all();
        a.touch();
    });
    cb!(ui, app, on_new_sheet, |a, u, | {
        if a.st.sheets.len() >= MAX_SHEETS {
            a.toast(&u, "Nombre maximum de feuilles atteint.");
            return;
        }
        let next = a.st.sheets.iter().filter_map(|s| s.compo.trim().parse::<u32>().ok()).max().unwrap_or(0) + 1;
        let base = a.st.sheets[a.st.cur].clone();
        let mut sh = Sheet::new_empty(&next.to_string(), base.subjects.clone());
        sh.students = base
            .students
            .iter()
            .map(|s| Student { nom: s.nom.clone(), sexe: s.sexe.clone(), abs: false, notes: vec![None; base.subjects.len()] })
            .collect();
        a.st.sheets.push(sh);
        a.st.cur = a.st.sheets.len() - 1;
        a.refresh_all();
        a.toast(&u, "Nouvelle feuille créée avec la liste des élèves.");
        a.touch();
    });
    cb!(ui, app, on_add_students, |a, u, t| {
        let n = t.trim().parse::<usize>().unwrap_or(1).clamp(1, 60);
        let cur = a.st.cur;
        a.st.sheets[cur].add_students(n);
        a.refresh_rows();
        a.touch();
        let _ = u;
    });
    cb!(ui, app, on_sort_rank, |a, _u, | {
        let cur = a.st.cur;
        let mut sh = a.st.sheets[cur].clone();
        sort_by_rank(&a.st, &mut sh);
        a.st.sheets[cur] = sh;
        a.refresh_rows();
        a.touch();
    });
    cb!(ui, app, on_sort_alpha, |a, _u, | {
        let cur = a.st.cur;
        sort_alpha(&mut a.st.sheets[cur]);
        a.refresh_rows();
        a.touch();
    });
    cb!(ui, app, on_export_xlsx, |a, u, | {
        let cur = a.st.cur;
        let name = format!("{}.xlsx", export::file_stem(&a.st, cur));
        match export::build_xlsx(&a.st, &[cur]) {
            Ok(b) => a.deliver(&u, &name, b, "Excel", &["xlsx"], false),
            Err(e) => a.toast(&u, &format!("L’export Excel a échoué : {e}")),
        }
    });
    cb!(ui, app, on_export_docx, |a, u, | {
        let cur = a.st.cur;
        let name = format!("{}.docx", export::file_stem(&a.st, cur));
        match export::build_docx(&a.st, cur) {
            Ok(b) => a.deliver(&u, &name, b, "Word", &["docx"], false),
            Err(e) => a.toast(&u, &format!("L’export Word a échoué : {e}")),
        }
    });
    cb!(ui, app, on_print_pdf, |a, u, | {
        let cur = a.st.cur;
        let name = format!("{}.pdf", export::file_stem(&a.st, cur));
        match export::build_pdf(&a.st, cur) {
            Ok(b) => a.deliver(&u, &name, b, "PDF", &["pdf"], true),
            Err(e) => a.toast(&u, &format!("L’impression a échoué : {e}")),
        }
    });
    cb!(ui, app, on_open_import, |a, u, | {
        a.imp = ImportState { names: vec![], checked: vec![], edited: vec![] };
        u.set_imp_text(ss(""));
        u.set_imp_msg(ss(""));
        u.set_imp_rows(ModelRc::default());
        u.set_imp_ocr_ready(Ocr::models_present(&a.dir.join("ocr")));
        u.set_imp_open(true);
    });
    cb!(ui, app, on_clear_notes, |a, _u, | {
        let cur = a.st.cur;
        for s in &mut a.st.sheets[cur].students {
            s.notes.iter_mut().for_each(|n| *n = None);
            s.abs = false;
        }
        a.refresh_rows();
        a.touch();
    });
    cb!(ui, app, on_clear_rows, |a, _u, | {
        let cur = a.st.cur;
        a.st.sheets[cur].students.clear();
        a.refresh_rows();
        a.touch();
    });
    cb!(ui, app, on_delete_sheet, |a, _u, | {
        if a.st.sheets.len() > 1 {
            let cur = a.st.cur;
            a.st.sheets.remove(cur);
            a.st.cur = a.st.cur.min(a.st.sheets.len() - 1);
            a.refresh_all();
            a.touch();
        }
    });
    cb!(ui, app, on_confirm_yes, |a, u, | {
        let k = u.get_confirm_kind();
        u.set_confirm_kind(0);
        let cur = a.st.cur;
        match k {
            1 => {
                for s in &mut a.st.sheets[cur].students {
                    s.notes.iter_mut().for_each(|n| *n = None);
                    s.abs = false;
                }
                a.refresh_rows();
            }
            2 => {
                a.st.sheets[cur].students.clear();
                a.refresh_rows();
            }
            3 => {
                if a.st.sheets.len() > 1 {
                    a.st.sheets.remove(cur);
                    a.st.cur = a.st.cur.min(a.st.sheets.len() - 1);
                    a.refresh_all();
                } else {
                    a.toast(&u, "Impossible : il doit rester au moins une feuille.");
                }
            }
            4 => {
                if let Some(s) = a.pending_restore.take() {
                    a.st = s;
                    a.refresh_all();
                    u.set_bk_msg(ss("Sauvegarde restaurée."));
                }
            }
            _ => {}
        }
        a.touch();
    });
    cb!(ui, app, on_toggle_subject, |a, u, name, on| {
        let cur = a.st.cur;
        let key = name.trim().to_uppercase();
        if on {
            let max = catalog()
                .into_iter()
                .chain(a.custom_subjects.clone())
                .find(|c| c.n.trim().to_uppercase() == key)
                .map(|c| c.max)
                .unwrap_or(20.0);
            if !a.st.sheets[cur].add_subject(name.as_str(), max) {
                a.toast(&u, "Nombre maximum de matières atteint.");
            }
        } else if let Some(j) = a.st.sheets[cur].subjects.iter().position(|s| s.n.trim().to_uppercase() == key) {
            a.st.sheets[cur].remove_subject(j);
        }
        a.refresh_rows();
        a.refresh_subjects();
        a.touch();
    });
    cb!(ui, app, on_add_subject, |a, u, name, max| {
        let cur = a.st.cur;
        let mx = parse_num(max.as_str()).unwrap_or(20.0).clamp(1.0, 1000.0);
        let nm = clean_text(name.trim(), 12);
        if nm.is_empty() {
            return;
        }
        if a.st.sheets[cur].add_subject(&nm, mx) {
            if !catalog().iter().any(|c| c.n.to_uppercase() == nm.to_uppercase()) && !a.custom_subjects.iter().any(|c| c.n.to_uppercase() == nm.to_uppercase()) {
                a.custom_subjects.push(Subject { n: nm, max: mx });
                a.save_settings();
            }
            a.refresh_rows();
            a.refresh_subjects();
            a.touch();
        } else {
            a.toast(&u, "Cette matière existe déjà (ou limite atteinte).");
        }
    });
    cb!(ui, app, on_sign_edited, |a, u, | {
        let cur = a.st.cur;
        a.st.sheets[cur].sign.maitre = clean_text(u.get_sign_maitre().as_str(), 80);
        a.st.sheets[cur].sign.directeur = clean_text(u.get_sign_dir().as_str(), 80);
        a.touch();
    });
    cb!(ui, app, on_meta_edited, |a, _u, k, t| {
        let m = &mut a.st.meta;
        let v = clean_text(t.as_str(), 200);
        match k.as_str() {
            "titre" => m.titre = if v.trim().is_empty() { None } else { Some(v) },
            "drena" => m.drena = v,
            "iepp" => m.iepp = v,
            "ecole" => m.ecole = v,
            "secteur" => m.secteur = v,
            "annee" => m.annee = v,
            "classe" => m.classe = v,
            "conseiller" => m.conseiller = v,
            _ => {}
        }
        a.touch();
    });
    // recherche
    cb!(ui, app, on_q_compo_edited, |a, u, _t| {
        for f in &mut a.q {
            f.sel = None;
        }
        a.refresh_search(&u);
    });
    cb!(ui, app, on_q_field_edited, |a, u, i, t| {
        if let Some(f) = a.q.get_mut(i as usize) {
            f.text = t.to_string();
            f.sel = None;
        }
        a.refresh_search(&u);
    });
    cb!(ui, app, on_q_pick, |a, u, fi, idx| {
        let compo = u.get_q_compo().to_string();
        let name = find_sheet(&a.st, &compo).and_then(|sh| sh.students.get(idx as usize)).map(|s| s.nom.clone());
        if let (Some(f), Some(n)) = (a.q.get_mut(fi as usize), name) {
            f.text = n;
            f.sel = Some(idx as usize);
        }
        a.refresh_search(&u);
    });
    cb!(ui, app, on_q_add_field, |a, u, | {
        if a.q.len() < 6 {
            a.q.push(QField { text: String::new(), sel: None });
        }
        a.refresh_search(&u);
    });
    cb!(ui, app, on_q_remove_field, |a, u, i| {
        if a.q.len() > 2 && (i as usize) < a.q.len() {
            a.q.remove(i as usize);
        }
        a.refresh_search(&u);
    });
    cb!(ui, app, on_page_changed, |a, u, p| {
        match p {
            2 => {
                if u.get_q_compo().is_empty() {
                    u.set_q_compo(ss(&a.st.sheets[a.st.cur].compo));
                }
                a.refresh_search(&u);
            }
            3 => a.refresh_stats(&u),
            4 => a.refresh_backup_info(),
            _ => {}
        }
    });
    // sauvegarde
    cb!(ui, app, on_bk_save_file, |a, u, | {
        let name = format!("sauvegarde-composition-{}.json", chrono::Local::now().format("%Y-%m-%d"));
        let json = a.st.to_backup_json(&chrono::Utc::now().to_rfc3339());
        a.deliver(&u, &name, json.into_bytes(), "Sauvegarde", &["json"], false);
        a.mark_backup();
    });
    cb!(ui, app, on_bk_load_file, |a, u, | {
        if let Some((_, bytes)) = a.pick_file("Sauvegarde", &["json", "txt"], &u) {
            let txt = filetext::decode_text(&bytes);
            a.ask_restore(&u, &txt);
        }
    });
    cb!(ui, app, on_bk_show, |a, u, | {
        let json = a.st.to_backup_json(&chrono::Utc::now().to_rfc3339());
        u.set_bk_text(ss(json));
        u.set_bk_msg(ss("Sélectionnez tout le texte (Ctrl+A) puis copiez-le (Ctrl+C) pour le coller dans un message ou une note."));
        a.mark_backup();
    });
    cb!(ui, app, on_bk_restore_text, |a, u, | {
        let t = u.get_bk_text().to_string();
        a.ask_restore(&u, &t);
    });
    cb!(ui, app, on_bk_export_all, |a, u, | {
        let all: Vec<usize> = (0..a.st.sheets.len()).collect();
        let cl = safe_name(&a.st.meta.classe);
        let name = format!("Compositions-{}.xlsx", if cl.is_empty() { "classe".into() } else { cl });
        match export::build_xlsx(&a.st, &all) {
            Ok(b) => a.deliver(&u, &name, b, "Excel", &["xlsx"], false),
            Err(e) => a.toast(&u, &format!("L’export Excel a échoué : {e}")),
        }
    });
    // import
    cb!(ui, app, on_imp_pick_file, |a, u, | {
        if let Some((name, bytes)) = a.pick_file("Liste d’élèves", &["txt", "csv", "xlsx", "docx", "pdf", "jpg", "jpeg", "png"], &u) {
            a.load_import_file(&u, &name, bytes);
        }
    });
    cb!(ui, app, on_imp_pick_photo, |a, u, | {
        if let Some((name, bytes)) = a.pick_file("Photo de la liste", &["jpg", "jpeg", "png"], &u) {
            a.load_import_file(&u, &name, bytes);
        }
    });
    cb!(ui, app, on_imp_analyze, |a, u, | {
        let t = u.get_imp_text().to_string();
        a.analyze_import(&u, &t);
    });
    cb!(ui, app, on_imp_toggle, |a, u, i, v| {
        if let Some(c) = a.imp.checked.get_mut(i as usize) {
            *c = v;
        }
        a.refresh_import_rows(&u);
    });
    cb!(ui, app, on_imp_name_edited, |a, _u, i, t| {
        if let Some(e) = a.imp.edited.get_mut(i as usize) {
            *e = t.to_string();
        }
    });
    cb!(ui, app, on_imp_go, |a, u, | {
        let cur = a.st.cur;
        let list: Vec<(String, Option<char>)> = a
            .imp
            .edited
            .iter()
            .zip(&a.imp.checked)
            .zip(&a.imp.names)
            .filter(|((n, c), _)| **c && !n.trim().is_empty())
            .map(|((n, _), orig)| (n.clone(), orig.sexe))
            .collect();
        if list.is_empty() {
            u.set_imp_msg(ss("Aucun élève coché."));
            return;
        }
        let (added, replaced) = importer::apply_import(&mut a.st.sheets[cur], &list);
        a.refresh_rows();
        u.set_imp_open(false);
        a.toast(&u, &format!("{added} ajouté(s), {replaced} remplacé(s) — vérifiez le sexe (touchez M/F pour changer)."));
        a.touch();
    });
    cb!(ui, app, on_imp_download_ocr, |a, u, | {
        a.download_ocr(&u);
    });
    // guide
    cb!(ui, app, on_tour_next, |a, u, | {
        a.tour_step(&u, 1);
    });
    cb!(ui, app, on_tour_prev, |a, u, | {
        a.tour_step(&u, -1);
    });
    cb!(ui, app, on_tour_skip, |a, u, | {
        u.set_tour_open(false);
        a.tour_i = -1;
        let _ = std::fs::write(a.dir.join("tour_done"), b"1");
        u.set_page(0);
    });
    // panda
    {
        let app = app.clone();
        ui.on_panda_clicked(move || {
            if let Ok(mut a) = app.try_borrow_mut() {
                a.mascot.event(Event::Click);
            }
        });
    }
    {
        let app = app.clone();
        ui.on_activity(move || {
            if let Ok(mut a) = app.try_borrow_mut() {
                a.mascot.event(Event::Activity);
            }
        });
    }
    {
        let app = app.clone();
        ui.on_pointer_moved(move |mx, my, w, h| {
            if let Ok(mut a) = app.try_borrow_mut() {
                let (mx, my, w, h) = (mx, my, w.max(1.0), h.max(1.0));
                let right = a.mascot.side_right;
                let cx = if right { w - 60.0 } else { 58.0 };
                let cy = h - 56.0 - 58.0 - 57.0;
                let (dx, dy) = (mx - cx, my - cy);
                let near = (dx * dx + dy * dy).sqrt() < 110.0;
                a.mascot.event(Event::Pointer { x: dx / (w * 0.45), y: dy / (h * 0.45), near });
            }
        });
    }
}

fn date_to_iso(s: &str) -> Option<String> {
    let p: Vec<&str> = s.split(|c| c == '/' || c == '-' || c == '.').collect();
    if p.len() != 3 {
        return None;
    }
    let (d, m, y) = if p[0].len() == 4 { (p[2], p[1], p[0]) } else { (p[0], p[1], p[2]) };
    let (d, m, y): (u32, u32, u32) = (d.parse().ok()?, m.parse().ok()?, y.parse().ok()?);
    if (1..=31).contains(&d) && (1..=12).contains(&m) && (1990..=2100).contains(&y) {
        Some(format!("{y:04}-{m:02}-{d:02}"))
    } else {
        None
    }
}

// ---------------------------------------------------------------------
// méthodes
// ---------------------------------------------------------------------
impl App {
    fn ui(&self) -> Option<MainWindow> {
        self.ui.upgrade()
    }

    fn touch(&mut self) {
        self.dirty = true;
        if let Some(u) = self.ui() {
            u.set_save_state(ss("dirty"));
        }
        let weak = self.ui.clone();
        let _ = weak;
        self.save_timer.stop();
        let me: *mut App = self;
        // enregistrement différé (600 ms après la dernière modification)
        self.save_timer.start(TimerMode::SingleShot, Duration::from_millis(600), move || {
            // SAFETY : l'App vit dans un Rc<RefCell<App>> qui survit au minuteur (déclaré dans l'App).
            let app = unsafe { &mut *me };
            app.save_now();
        });
    }

    pub fn save_now(&mut self) {
        let json = match serde_json::to_string(&self.st) {
            Ok(j) => j,
            Err(_) => return,
        };
        let tmp = self.dir.join("state.json.tmp");
        let ok = std::fs::create_dir_all(&self.dir).is_ok() && std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, self.dir.join("state.json")).is_ok();
        self.dirty = !ok;
        if let Some(u) = self.ui() {
            u.set_save_state(ss(if ok { "ok" } else { "error" }));
        }
    }

    fn save_settings(&self) {
        let v = serde_json::json!({"custom_subjects": self.custom_subjects, "last_backup": self.last_backup});
        let _ = std::fs::write(self.dir.join("settings.json"), v.to_string());
    }

    fn mark_backup(&mut self) {
        self.last_backup = chrono::Local::now().format("%d/%m/%Y à %H:%M").to_string();
        self.save_settings();
        self.refresh_backup_info();
    }

    fn refresh_backup_info(&self) {
        if let Some(u) = self.ui() {
            u.set_bk_last(ss(if self.last_backup.is_empty() { "jamais" } else { &self.last_backup }));
        }
    }

    pub fn toast(&mut self, u: &MainWindow, msg: &str) {
        u.set_toast(ss(msg));
        let weak = u.as_weak();
        self.toast_timer.start(TimerMode::SingleShot, Duration::from_millis(4500), move || {
            if let Some(u) = weak.upgrade() {
                u.set_toast(ss(""));
            }
        });
    }

    // ---------- rafraîchissement de l'affichage ----------
    fn row_edit(&self, i: usize) -> crate::RowEdit {
        let sh = &self.st.sheets[self.st.cur];
        let s = &sh.students[i];
        crate::RowEdit {
            nom: ss(&s.nom),
            sexe: ss(&s.sexe),
            abs: s.abs,
            notes: strs(s.notes.iter().map(|n| n.map(num_fr).unwrap_or_default()).collect()),
        }
    }

    fn update_row(&mut self, i: usize) {
        if i < self.rows.row_count() {
            let r = self.row_edit(i);
            self.rows.set_row_data(i, r);
        }
    }

    fn refresh_rows(&mut self) {
        let sh = &self.st.sheets[self.st.cur];
        let v: Vec<crate::RowEdit> = (0..sh.students.len()).map(|i| self.row_edit(i)).collect();
        let nsub = sh.subjects.len() as i32;
        self.rows.set_vec(v);
        if let Some(u) = self.ui() {
            u.set_n_subjs(nsub);
        }
        self.refresh_subs();
        self.refresh_calc();
    }

    fn refresh_subs(&self) {
        if let Some(u) = self.ui() {
            let sh = &self.st.sheets[self.st.cur];
            let v: Vec<crate::SubjCol> = sh.subjects.iter().map(|m| crate::SubjCol { name: ss(&m.n), max: ss(num_fr(m.max)) }).collect();
            u.set_subs(ModelRc::from(Rc::new(VecModel::from(v))));
        }
    }

    fn refresh_calc(&mut self) {
        let Some(u) = self.ui() else { return };
        let sh = &self.st.sheets[self.st.cur];
        let c = calc_sheet(&self.st, sh);
        let v: Vec<crate::RowCalc> = sh
            .students
            .iter()
            .zip(&c.rows)
            .enumerate()
            .map(|(i, (s, r))| {
                let over: Vec<bool> = s
                    .notes
                    .iter()
                    .enumerate()
                    .map(|(j, n)| n.map(|v| v > sh.subjects.get(j).map(|m| m.max).unwrap_or(0.0)).unwrap_or(false))
                    .collect();
                let ok = r.ranked();
                crate::RowCalc {
                    n: i as i32 + 1,
                    total: ss(if s.abs { "ABS".to_string() } else if r.has { f2_trim(r.total) } else { String::new() }),
                    moy: ss(if ok { f2(r.moy) } else { String::new() }),
                    rang: ss(if ok { rk(r.rang) } else { String::new() }),
                    state: if s.abs { 3 } else if ok { if r.admis { 1 } else { 2 } } else { 0 },
                    over: bools(over),
                    first: ok && r.rang == 1,
                }
            })
            .collect();
        self.calc.set_vec(v);
        u.set_sum_max(ss(num_fr(c.sum_max)));
        u.set_n_abs(ss(c.n_abs.to_string()));
        u.set_n_rank(ss(c.n_present.to_string()));
        // récapitulatif
        let rc = recap(sh, &c);
        let lines: Vec<crate::RecapRow> = recap_lines(&rc).into_iter().map(|(l, a, b, t)| crate::RecapRow { l: ss(l), a: ss(a), b: ss(b), t: ss(t) }).collect();
        u.set_recap(ModelRc::from(Rc::new(VecModel::from(lines))));
        if u.get_page() == 3 {
            self.refresh_stats(&u);
        }
    }

    fn refresh_tabs(&self) {
        if let Some(u) = self.ui() {
            let tabs: Vec<SharedString> = self.st.sheets.iter().map(|s| ss(format!("Compo n°{}", s.compo))).collect();
            u.set_sheet_tabs(ModelRc::from(Rc::new(VecModel::from(tabs))));
            u.set_cur_sheet(self.st.cur as i32);
        }
    }

    fn refresh_subjects(&self) {
        let Some(u) = self.ui() else { return };
        let sh = &self.st.sheets[self.st.cur];
        let have: Vec<String> = sh.subjects.iter().map(|s| s.n.trim().to_uppercase()).collect();
        let mut list: Vec<Subject> = catalog();
        for c in &self.custom_subjects {
            if !list.iter().any(|x| x.n.to_uppercase() == c.n.to_uppercase()) {
                list.push(c.clone());
            }
        }
        for m in &sh.subjects {
            if !list.iter().any(|x| x.n.trim().to_uppercase() == m.n.trim().to_uppercase()) {
                list.push(m.clone());
            }
        }
        let v: Vec<crate::SubjOpt> = list
            .iter()
            .map(|c| crate::SubjOpt { name: ss(&c.n), max: ss(num_fr(c.max)), on: have.contains(&c.n.trim().to_uppercase()) })
            .collect();
        u.set_subj_opts(ModelRc::from(Rc::new(VecModel::from(v))));
    }

    pub fn refresh_all(&mut self) {
        self.refresh_tabs();
        let Some(u) = self.ui() else { return };
        let sh = &self.st.sheets[self.st.cur];
        u.set_compo(ss(&sh.compo));
        u.set_date(ss(export::date_fr(&sh.date)));
        u.set_seuil(ss(num_fr(self.st.meta.seuil)));
        u.set_moymax(ss(num_fr(self.st.meta.moy_max)));
        u.set_sign_maitre(ss(&sh.sign.maitre));
        u.set_sign_dir(ss(&sh.sign.directeur));
        let m = &self.st.meta;
        u.set_m_titre(ss(m.titre.clone().unwrap_or_default()));
        u.set_m_drena(ss(&m.drena));
        u.set_m_iepp(ss(&m.iepp));
        u.set_m_ecole(ss(&m.ecole));
        u.set_m_secteur(ss(&m.secteur));
        u.set_m_annee(ss(&m.annee));
        u.set_m_classe(ss(&m.classe));
        u.set_m_conseiller(ss(&m.conseiller));
        self.refresh_subjects();
        self.refresh_rows();
    }

    fn refresh_stats(&self, u: &MainWindow) {
        let sh = &self.st.sheets[self.st.cur];
        let nn = named(sh);
        let v: Vec<crate::StatCard> = subject_stats(sh)
            .into_iter()
            .map(|s| {
                let n = s.n.max(1) as f32;
                let w = |k: usize| if s.n > 0 { s.buckets[k] as f32 / n } else { 0.0 };
                crate::StatCard {
                    name: ss(format!("{}  / {}", s.name, num_fr(s.max))),
                    kpi1: ss(format!("Moyenne : {} / {}", f2(s.moy), num_fr(s.max))),
                    kpi2: ss(format!("Réussite : {} %", f2(s.reussite_pct))),
                    c0: ss(s.buckets[0].to_string()),
                    c1: ss(s.buckets[1].to_string()),
                    c2: ss(s.buckets[2].to_string()),
                    c3: ss(s.buckets[3].to_string()),
                    w0: w(0),
                    w1: w(1),
                    w2: w(2),
                    w3: w(3),
                    foot: ss(format!("{} élève(s) noté(s) sur {}", s.n, nn)),
                }
            })
            .collect();
        u.set_stats(ModelRc::from(Rc::new(VecModel::from(v))));
    }

    fn refresh_search(&mut self, u: &MainWindow) {
        let compo = u.get_q_compo().to_string();
        let sh = find_sheet(&self.st, &compo).cloned();
        let mut msg = String::new();
        let typed = self.q.iter().any(|f| !f.text.trim().is_empty());
        if compo.trim().is_empty() {
            if typed {
                msg = "Saisissez d’abord le numéro de la composition.".into();
            }
        } else if sh.is_none() {
            let list: Vec<String> = self.st.sheets.iter().map(|s| s.compo.clone()).collect();
            msg = format!("Aucune composition n°{}. Disponibles : {}.", compo.trim(), list.join(", "));
        }
        let fields: Vec<crate::QField> = self
            .q
            .iter()
            .map(|f| {
                let sugs: Vec<crate::Sug> = match (&sh, f.sel) {
                    (Some(sh), None) => {
                        let idx = suggest(sh, &f.text);
                        if idx.is_empty() && !f.text.trim().is_empty() {
                            vec![crate::Sug { idx: -1, label: ss("Aucun élève trouvé") }]
                        } else {
                            idx.into_iter().take(8).map(|i| crate::Sug { idx: i as i32, label: ss(&sh.students[i].nom) }).collect()
                        }
                    }
                    _ => vec![],
                };
                crate::QField { text: ss(&f.text), sugs: ModelRc::from(Rc::new(VecModel::from(sugs))) }
            })
            .collect();
        u.set_q_fields(ModelRc::from(Rc::new(VecModel::from(fields))));
        u.set_q_msg(ss(msg));
        let picks: Vec<usize> = self.q.iter().filter_map(|f| f.sel).collect();
        let mut rows: Vec<crate::CmpRow> = vec![];
        let (mut cols, mut resume, mut evol) = (vec![], String::new(), String::new());
        if let Some(sh) = &sh {
            if let Some(c) = compare(&self.st, sh, &picks) {
                cols = c.cols.iter().map(|x| x.nom.clone()).collect();
                for (k, label) in c.labels.iter().enumerate() {
                    let cells: Vec<String> = c.cols.iter().map(|x| x.cells[k].clone()).collect();
                    let best: Vec<bool> = (0..c.cols.len()).map(|ci| c.best[k].contains(&ci)).collect();
                    rows.push(crate::CmpRow { label: ss(label), cells: strs(cells), best: bools(best), tint: ModelRc::from(Rc::new(VecModel::from(vec![0i32; c.cols.len()]))) });
                }
                rows.push(crate::CmpRow {
                    label: ss("Décision"),
                    cells: strs(c.cols.iter().map(|x| x.decision.clone()).collect()),
                    best: bools(vec![false; c.cols.len()]),
                    tint: ModelRc::from(Rc::new(VecModel::from(c.cols.iter().map(|x| match x.admis { Some(true) => 1, Some(false) => 2, None => 0 }).collect::<Vec<i32>>()))),
                });
                resume = c.resume;
                evol = c.evolution.join("\n");
            }
        }
        u.set_q_cols(strs(cols));
        u.set_q_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        u.set_q_resume(ss(resume));
        u.set_q_evol(ss(evol));
    }

    // ---------- fichiers ----------
    /// Enregistre un fichier : boîte de dialogue sur ordinateur, dossier de l'application sur Android.
    fn deliver(&mut self, u: &MainWindow, name: &str, bytes: Vec<u8>, label: &str, exts: &[&str], open_after: bool) {
        #[cfg(all(feature = "desktop", not(target_os = "android")))]
        {
            let path = if open_after {
                // impression : fichier temporaire ouvert dans le lecteur PDF du système
                let p = std::env::temp_dir().join(name);
                Some(p)
            } else {
                rfd::FileDialog::new().set_file_name(name).add_filter(label, exts).save_file()
            };
            match path {
                Some(p) => match std::fs::write(&p, &bytes) {
                    Ok(_) => {
                        if open_after {
                            open_with_system(&p);
                            self.toast(u, "PDF ouvert : utilisez Imprimer dans le lecteur.");
                        } else {
                            self.toast(u, &format!("Enregistré : {}", p.display()));
                        }
                    }
                    Err(e) => self.toast(u, &format!("Enregistrement impossible : {e}")),
                },
                None => self.toast(u, "Enregistrement annulé."),
            }
            let _ = exts;
            let _ = label;
        }
        #[cfg(not(all(feature = "desktop", not(target_os = "android"))))]
        {
            let _ = (label, exts, open_after);
            let folder = self.dir.join("exports");
            let _ = std::fs::create_dir_all(&folder);
            let p = folder.join(name);
            match std::fs::write(&p, &bytes) {
                Ok(_) => self.toast(u, &format!("Enregistré : {}", p.display())),
                Err(e) => self.toast(u, &format!("Enregistrement impossible : {e}")),
            }
        }
    }

    /// Choisit un fichier à lire.
    fn pick_file(&mut self, label: &str, exts: &[&str], u: &MainWindow) -> Option<(String, Vec<u8>)> {
        #[cfg(all(feature = "desktop", not(target_os = "android")))]
        {
            let p = rfd::FileDialog::new().add_filter(label, exts).pick_file()?;
            let name = p.file_name()?.to_string_lossy().to_string();
            match std::fs::read(&p) {
                Ok(b) => Some((name, b)),
                Err(e) => {
                    self.toast(u, &format!("Lecture impossible : {e}"));
                    None
                }
            }
        }
        #[cfg(not(all(feature = "desktop", not(target_os = "android"))))]
        {
            // Android : dernier fichier déposé dans le dossier « import » de l'application.
            let _ = label;
            let folder = self.dir.join("import");
            let _ = std::fs::create_dir_all(&folder);
            let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
            for e in std::fs::read_dir(&folder).ok()?.flatten() {
                let p = e.path();
                let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
                if exts.contains(&ext.as_str()) {
                    let t = e.metadata().ok()?.modified().ok()?;
                    if best.as_ref().map(|b| t > b.0).unwrap_or(true) {
                        best = Some((t, p));
                    }
                }
            }
            match best {
                Some((_, p)) => Some((p.file_name()?.to_string_lossy().to_string(), std::fs::read(&p).ok()?)),
                None => {
                    self.toast(u, &format!("Aucun fichier. Copiez-le dans : {}", folder.display()));
                    None
                }
            }
        }
    }

    fn ask_restore(&mut self, u: &MainWindow, txt: &str) {
        match AppState::from_backup_text(txt) {
            Ok(s) => {
                u.set_bk_msg(ss(format!("Sauvegarde reconnue : {} feuille(s). Confirmez pour remplacer les données actuelles.", s.sheets.len())));
                self.pending_restore = Some(s);
                u.set_confirm_text(ss("Remplacer toutes les données actuelles par cette sauvegarde ?"));
                u.set_confirm_kind(4);
            }
            Err(e) => {
                self.pending_restore = None;
                u.set_bk_msg(ss(e));
            }
        }
    }

    // ---------- import ----------
    fn load_import_file(&mut self, u: &MainWindow, name: &str, bytes: Vec<u8>) {
        u.set_imp_msg(ss(format!("Lecture de « {name} »…")));
        match filetext::extract(name, &bytes) {
            Err(e) => u.set_imp_msg(ss(e)),
            Ok(ex) => {
                if !ex.images.is_empty() && ex.text.trim().is_empty() {
                    self.run_ocr(u, ex.images, ex.note);
                } else {
                    u.set_imp_text(ss(&ex.text));
                    self.analyze_import(u, &ex.text);
                    if !ex.note.is_empty() {
                        let m = format!("{} {}", ex.note, u.get_imp_msg());
                        u.set_imp_msg(ss(m));
                    }
                }
            }
        }
    }

    fn analyze_import(&mut self, u: &MainWindow, txt: &str) {
        if txt.len() > 5 * 1024 * 1024 {
            u.set_imp_msg(ss("Texte trop long (max 5 Mo)."));
            return;
        }
        if txt.trim().is_empty() {
            u.set_imp_msg(ss("Collez une liste ou choisissez un fichier."));
            return;
        }
        let names = importer::parse_table(txt);
        if names.is_empty() {
            u.set_imp_msg(ss("Aucun nom reconnu."));
            u.set_imp_rows(ModelRc::default());
            self.imp = ImportState { names: vec![], checked: vec![], edited: vec![] };
            return;
        }
        self.imp.checked = vec![true; names.len()];
        self.imp.edited = names.iter().map(|n| n.nom.clone()).collect();
        self.imp.names = names;
        let sh = &self.st.sheets[self.st.cur];
        let have: std::collections::HashSet<String> = sh.students.iter().map(|s| norm_name(&s.nom)).collect();
        let dup = self.imp.edited.iter().filter(|n| have.contains(&norm_name(n))).count();
        u.set_imp_msg(ss(format!(
            "{} nom(s) reconnu(s) · {} à ajouter · {} à remplacer. Vérifiez, corrigez si besoin, puis importez.",
            self.imp.names.len(),
            self.imp.names.len() - dup,
            dup
        )));
        self.refresh_import_rows(u);
    }

    fn refresh_import_rows(&self, u: &MainWindow) {
        let sh = &self.st.sheets[self.st.cur];
        let have: std::collections::HashSet<String> = sh.students.iter().map(|s| norm_name(&s.nom)).collect();
        let v: Vec<crate::ImpRow> = self
            .imp
            .names
            .iter()
            .enumerate()
            .map(|(i, n)| crate::ImpRow {
                nom: ss(&self.imp.edited[i]),
                sexe: ss(n.sexe.map(|c| c.to_string()).unwrap_or_else(|| "—".into())),
                status: ss(if have.contains(&norm_name(&self.imp.edited[i])) { "Remplacer" } else { "Ajouter" }),
                checked: self.imp.checked[i],
            })
            .collect();
        u.set_imp_rows(ModelRc::from(Rc::new(VecModel::from(v))));
    }

    fn run_ocr(&mut self, u: &MainWindow, images: Vec<Vec<u8>>, note: String) {
        let dir = self.dir.join("ocr");
        if !Ocr::models_present(&dir) {
            u.set_imp_ocr_ready(false);
            u.set_imp_msg(ss("Le module de lecture de photos n’est pas encore installé : touchez « Télécharger le module… » (une seule fois, connexion Internet requise)."));
            return;
        }
        u.set_imp_msg(ss(if note.is_empty() { "Lecture de la photo (OCR)…".to_string() } else { note }));
        let weak = u.as_weak();
        std::thread::spawn(move || {
            let res: Result<String, String> = (|| {
                let ocr = Ocr::load(&dir)?;
                let mut all = String::new();
                for img in images.iter().take(20) {
                    all.push_str(&ocr.read_image(img)?);
                }
                Ok(all)
            })();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(u) = weak.upgrade() {
                    match res {
                        Ok(t) => u.set_imp_text(ss(t)),
                        Err(e) => u.set_imp_msg(ss(format!("Lecture impossible : {e}"))),
                    }
                    if !u.get_imp_text().is_empty() {
                        u.invoke_imp_analyze();
                    }
                }
            });
        });
    }

    fn download_ocr(&mut self, u: &MainWindow) {
        #[cfg(feature = "ocr")]
        {
            let dir = self.dir.join("ocr");
            u.set_imp_msg(ss("Téléchargement du module de lecture de photos…"));
            let weak = u.as_weak();
            std::thread::spawn(move || {
                let res: Result<(), String> = (|| {
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    for (url, file) in [
                        (compo_core::ocr::DETECTION_URL, compo_core::ocr::DETECTION_FILE),
                        (compo_core::ocr::RECOGNITION_URL, compo_core::ocr::RECOGNITION_FILE),
                    ] {
                        let resp = ureq::get(url).timeout(Duration::from_secs(120)).call().map_err(|e| e.to_string())?;
                        let mut buf = vec![];
                        std::io::copy(&mut resp.into_reader(), &mut buf).map_err(|e| e.to_string())?;
                        std::fs::write(dir.join(file), buf).map_err(|e| e.to_string())?;
                    }
                    Ok(())
                })();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(u) = weak.upgrade() {
                        match res {
                            Ok(_) => {
                                u.set_imp_ocr_ready(true);
                                u.set_imp_msg(ss("Module installé. Choisissez maintenant une photo."));
                            }
                            Err(e) => u.set_imp_msg(ss(format!("Téléchargement impossible : {e}"))),
                        }
                    }
                });
            });
        }
        #[cfg(not(feature = "ocr"))]
        {
            u.set_imp_msg(ss("La lecture de photos n’est pas incluse dans cette version."));
        }
    }

    // ---------- guide ----------
    fn tour_step(&mut self, u: &MainWindow, d: i32) {
        let steps: [(&str, &str, i32); 7] = [
            ("Bienvenue 👋", "Cette application calcule automatiquement les moyennes, le classement et les statistiques de votre classe. Suivez ce guide en 7 étapes (30 secondes).", 0),
            ("En-tête de la classe", "Dans l’onglet « Classe », remplissez DRENA, IEPP, école, classe… Ces informations apparaissent dans les exports Excel, Word et PDF.", 1),
            ("Saisir les notes", "Dans « Notes », tapez les notes directement dans les cases. La moyenne et le rang se colorent en vert (admis) ou rouge (échec). Touchez ABS. pour un absent, touchez M/F pour changer le sexe. Les colonnes N° et NOM restent fixes quand vous faites défiler à droite.", 0),
            ("Boutons regroupés", "En bas : ＋ ajoute des élèves, « Trier », « Exporter » (PDF, Excel, Word) et « Outils » (importer des noms, récapitulatif, signatures, vider…).", 0),
            ("Recherche & comparaison", "L’onglet « Chercher » compare les notes de plusieurs élèves côte à côte et montre leur évolution entre compositions.", 2),
            ("Sauvegarde", "L’onglet « Données » permet d’enregistrer, copier ou restaurer vos données. La pastille en haut indique l’état (vert : enregistré).", 4),
            ("Statistiques par matière", "L’onglet « Stats » montre la répartition des élèves par tranche de notes et le taux de réussite pour chaque matière.", 3),
        ];
        if d > 0 && self.tour_i >= 6 {
            u.set_tour_open(false);
            self.tour_i = -1;
            let _ = std::fs::write(self.dir.join("tour_done"), b"1");
            u.set_page(0);
            return;
        }
        self.tour_i = (self.tour_i + d).clamp(0, 6);
        let (t, x, page) = steps[self.tour_i as usize];
        u.set_page(page);
        if page == 2 || page == 3 || page == 4 {
            u.invoke_page_changed(page);
        }
        u.set_tour_title(ss(t));
        u.set_tour_text(ss(x));
        u.set_tour_step(ss(format!("{} / 7", self.tour_i + 1)));
    }

    // ---------- panda ----------
    fn tick_panda(&mut self, dt: f32) {
        self.mascot.tick(dt);
        let Some(u) = self.ui() else { return };
        let (w, h) = (150usize, 165usize);
        let img = panda::render(&self.mascot.pose, w, h);
        let mut buf = SharedPixelBuffer::<slint::Rgba8Pixel>::new(w as u32, h as u32);
        buf.make_mut_bytes().copy_from_slice(&img.rgba);
        u.set_panda(slint::Image::from_rgba8(buf));
        u.set_bubble(ss(self.mascot.bubble.clone().unwrap_or_default()));
        u.set_panda_right(self.mascot.side_right);
    }
}

#[cfg(all(feature = "desktop", not(target_os = "android")))]
fn open_with_system(p: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}
