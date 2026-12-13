//! Outil de test : rend l'interface sans écran (moteur logiciel) et enregistre des captures PNG.
//! Usage : COMPO_DATA=/tmp/d cargo run --features screenshot --bin screenshot -- /tmp/out [largeur] [hauteur]
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};
use std::rc::Rc;
use std::time::{Duration, Instant};

struct P {
    win: Rc<MinimalSoftwareWindow>,
    start: Instant,
}
impl Platform for P {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.win.clone())
    }
    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or("/tmp/shots".into());
    let w: u32 = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(480);
    let h: u32 = args.get(3).and_then(|x| x.parse().ok()).unwrap_or(820);
    std::fs::create_dir_all(&out).unwrap();
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(P { win: win.clone(), start: Instant::now() })).unwrap();
    let (ui, app) = compo_app::build_app().unwrap();
    win.set_size(PhysicalSize::new(w, h));
    ui.show().unwrap();
    let shot = |name: &str| {
        for _ in 0..6 {
            slint::platform::update_timers_and_animations();
            std::thread::sleep(Duration::from_millis(60));
        }
        let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
        win.draw_if_needed(|r| {
            r.render(&mut buf, w as usize);
        });
        // forcer un rendu complet
        win.request_redraw();
        win.draw_if_needed(|r| {
            r.render(&mut buf, w as usize);
        });
        let raw: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(format!("{out}/{name}.png"), &raw, w, h, image::ColorType::Rgb8).unwrap();
        println!("ok {name}");
    };
    shot("1_notes");
    // quelques notes saisies pour vérifier le recalcul
    ui.invoke_note_edited(0, 0, "45".into());
    ui.invoke_abs_toggle(3);
    ui.invoke_sort_rank();
    shot("2_notes_modif");
    ui.set_page(1);
    shot("3_classe");
    ui.set_page(2);
    ui.invoke_page_changed(2);
    ui.invoke_q_field_edited(0, "zal".into());
    shot("4_recherche_sugg");
    ui.invoke_q_pick(0, 1);
    ui.invoke_q_field_edited(1, "doum".into());
    ui.invoke_q_pick(1, 0);
    shot("5_recherche");
    ui.set_page(3);
    ui.invoke_page_changed(3);
    shot("6_stats");
    ui.set_page(4);
    ui.invoke_page_changed(4);
    shot("7_donnees");
    ui.set_page(0);
    ui.set_recap_open(true);
    shot("8_recap");
    ui.set_recap_open(false);
    ui.set_subj_open(true);
    shot("9_matieres");
    ui.set_subj_open(false);
    ui.set_imp_open(true);
    ui.set_imp_text("1. KOUASSI AMENAN\n2. TRAORE Moussa M\n3. DOUMBIA FANTA".into());
    ui.invoke_imp_analyze();
    shot("10_import");
    ui.set_imp_open(false);
    ui.set_tour_open(true);
    ui.invoke_tour_next();
    shot("11_guide");
    drop(app);
}
