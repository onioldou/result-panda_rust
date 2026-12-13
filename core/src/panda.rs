//! Panda 3D « Bambou » : modèle fait d'ellipsoïdes, rendu par lancer de rayons sur le processeur
//! (aucune carte graphique ni WebGL requis → fonctionne identique sur ordinateur et Android),
//! plus la petite « personnalité » de la mascotte (clignement, bâillement, sommeil, balade…).
use std::f32::consts::PI;

type V3 = [f32; 3];
type M3 = [[f32; 3]; 3]; // lignes

fn mm(a: &M3, b: &M3) -> M3 {
    let mut o = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            o[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    o
}
fn mv(a: &M3, v: V3) -> V3 {
    [0, 1, 2].map(|i| a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2])
}
fn mvt(a: &M3, v: V3) -> V3 {
    [0, 1, 2].map(|i| a[0][i] * v[0] + a[1][i] * v[1] + a[2][i] * v[2])
}
fn rx(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[1., 0., 0.], [0., c, -s], [0., s, c]]
}
fn ry(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, 0., s], [0., 1., 0.], [-s, 0., c]]
}
fn rz(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.], [s, c, 0.], [0., 0., 1.]]
}
const ID: M3 = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

/// Transformation rigide : rotation + translation.
#[derive(Clone, Copy)]
struct Xf {
    r: M3,
    t: V3,
}
impl Xf {
    fn id() -> Xf {
        Xf { r: ID, t: [0.; 3] }
    }
    fn tr(x: f32, y: f32, z: f32) -> Xf {
        Xf { r: ID, t: [x, y, z] }
    }
    fn rot(r: M3) -> Xf {
        Xf { r, t: [0.; 3] }
    }
    fn then(&self, o: Xf) -> Xf {
        // self ∘ o  (o appliqué d'abord)
        let t = mv(&self.r, o.t);
        Xf { r: mm(&self.r, &o.r), t: [t[0] + self.t[0], t[1] + self.t[1], t[2] + self.t[2]] }
    }
    fn pt(&self, p: V3) -> V3 {
        let q = mv(&self.r, p);
        [q[0] + self.t[0], q[1] + self.t[1], q[2] + self.t[2]]
    }
}

#[derive(Clone, Copy)]
struct Ell {
    c: V3,
    r: V3,
    rot: M3,
    col: V3,
    spec: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub blink: f32, // 0 ouvert … 1 fermé
    pub mouth: f32, // 0 fermée … 1 bâille
    pub arm_l: f32,
    pub arm_r: f32,
    pub bob: f32,
    pub body_roll: f32,
    pub breath: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub lift_l: f32,
    pub lift_r: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Pose { yaw: 0., pitch: 0., roll: 0., blink: 0., mouth: 0., arm_l: -0.2, arm_r: 0.2, bob: 0., body_roll: 0., breath: 1., look_x: 0., look_y: 0., lift_l: 0., lift_r: 0. }
    }
}

const W: V3 = [1., 1., 1.];
const BK: V3 = [0.11, 0.11, 0.13];
const GR: V3 = [0.42, 0.42, 0.46];
const PK: V3 = [0.98, 0.64, 0.72];
const TG: V3 = [0.9, 0.4, 0.45];
const EYEW: V3 = [0.98, 0.98, 1.0];

fn build(p: &Pose) -> Vec<Ell> {
    let mut v: Vec<Ell> = Vec::with_capacity(48);
    let mut part = |x: &Xf, c: V3, r: V3, col: V3, spec: f32, rzv: f32| {
        let local = Xf { r: rz(rzv), t: c };
        let w = x.then(local);
        v.push(Ell { c: w.t, r, rot: w.r, col, spec });
    };
    let root = Xf::tr(0., p.bob, 0.).then(Xf::rot(rz(p.body_roll)));
    // corps
    part(&root, [0., -0.62, 0.], [0.86 * p.breath, 0.78 * p.breath, 0.72 * p.breath], W, 0.12, 0.);
    // jambes + plantes
    part(&root, [-0.5, -1.3 + p.lift_l, 0.42], [0.33, 0.25, 0.42], BK, 0.25, 0.);
    part(&root, [0.5, -1.3 + p.lift_r, 0.42], [0.33, 0.25, 0.42], BK, 0.25, 0.);
    part(&root, [-0.5, -1.27 + p.lift_l, 0.7], [0.2, 0.12, 0.14], GR, 0.1, 0.);
    part(&root, [0.5, -1.27 + p.lift_r, 0.7], [0.2, 0.12, 0.14], GR, 0.1, 0.);
    // bras
    let sh_l = root.then(Xf::tr(-0.8, -0.12, 0.18)).then(Xf::rot(rz(p.arm_l)));
    let sh_r = root.then(Xf::tr(0.8, -0.12, 0.18)).then(Xf::rot(rz(p.arm_r)));
    part(&sh_l, [0., -0.42, 0.], [0.24, 0.52, 0.29], BK, 0.3, 0.);
    part(&sh_r, [0., -0.42, 0.], [0.24, 0.52, 0.29], BK, 0.3, 0.);
    // queue
    part(&root, [0., -1.0, -0.78], [0.22, 0.22, 0.22], W, 0.1, 0.);
    // tête (pivot au cou)
    let head = root
        .then(Xf::tr(0., 0.12, 0.))
        .then(Xf::rot(ry(p.yaw)))
        .then(Xf::rot(rx(-p.pitch)))
        .then(Xf::rot(rz(-p.roll)))
        .then(Xf::tr(0., -0.12, 0.));
    part(&head, [0., 0.55, 0.05], [0.86, 0.74, 0.76], W, 0.2, 0.);
    part(&head, [-0.6, 1.13, 0.], [0.28, 0.28, 0.2], BK, 0.3, 0.);
    part(&head, [0.6, 1.13, 0.], [0.28, 0.28, 0.2], BK, 0.3, 0.);
    part(&head, [-0.6, 1.13, 0.14], [0.15, 0.15, 0.08], GR, 0.1, 0.);
    part(&head, [0.6, 1.13, 0.14], [0.15, 0.15, 0.08], GR, 0.1, 0.);
    // taches des yeux
    part(&head, [-0.31, 0.62, 0.66], [0.2, 0.27, 0.13], BK, 0.5, 0.42);
    part(&head, [0.31, 0.62, 0.66], [0.2, 0.27, 0.13], BK, 0.5, -0.42);
    let ey = 1.0 - p.blink * 0.92;
    let ox = p.look_x * 0.03;
    let oy = -p.look_y * 0.025;
    for sx in [-1.0f32, 1.0] {
        part(&head, [0.3 * sx, 0.65, 0.755], [0.085, 0.09 * ey, 0.05], EYEW, 0.9, 0.);
        part(&head, [0.3 * sx + ox, 0.65 + oy, 0.785], [0.055, 0.06 * ey, 0.035], BK, 1.0, 0.);
        part(&head, [0.3 * sx + ox + 0.015, 0.675 + oy, 0.81], [0.017, 0.017 * ey, 0.012], EYEW, 1.0, 0.);
    }
    // museau, nez, joues
    part(&head, [0., 0.47, 0.74], [0.2, 0.14, 0.1], [0.97, 0.97, 0.99], 0.1, 0.);
    part(&head, [0., 0.52, 0.8], [0.12, 0.075, 0.07], BK, 0.8, 0.);
    part(&head, [-0.57, 0.38, 0.55], [0.13, 0.09, 0.06], PK, 0.0, 0.);
    part(&head, [0.57, 0.38, 0.55], [0.13, 0.09, 0.06], PK, 0.0, 0.);
    // bouche
    if p.mouth > 0.15 {
        part(&head, [0., 0.36, 0.78], [0.09, 0.02 + 0.1 * p.mouth, 0.04], [0.28, 0.06, 0.1], 0.2, 0.);
        part(&head, [0., 0.31 - 0.03 * p.mouth, 0.8], [0.06, 0.03 * p.mouth + 0.005, 0.03], TG, 0.3, 0.);
    } else {
        for q in -2i32..=2 {
            let y = 0.385 + (2 - q.abs()) as f32 * -0.012 * -1.0 * 0.0 + (if q.abs() == 2 { 0.018 } else { 0.0 }) - 0.0;
            part(&head, [q as f32 * 0.034, y, 0.84], [0.014, 0.014, 0.014], BK, 0.3, 0.);
        }
    }
    v
}

// ---------- rendu par lancer de rayons ----------
pub struct Image {
    pub w: usize,
    pub h: usize,
    /// RGBA (alpha non prémultiplié)
    pub rgba: Vec<u8>,
}

struct Prep {
    c: V3,
    inv: [V3; 3], // lignes de S^-1 R^T
    rot: M3,
    r: V3,
    col: V3,
    spec: f32,
}

pub fn render(pose: &Pose, w: usize, h: usize) -> Image {
    let ells = build(pose);
    // vue : T(0,.02,-6.3) · RX(.1)  → on travaille en espace « vue »
    let rv = rx(0.1);
    let tv: V3 = [0., 0.02, -6.3];
    let prep: Vec<Prep> = ells
        .iter()
        .map(|e| {
            let cw = e.c;
            let cv_ = mv(&rv, cw);
            let c = [cv_[0] + tv[0], cv_[1] + tv[1], cv_[2] + tv[2]];
            let rot = mm(&rv, &e.rot); // local → vue
            // inverse : p_local = S^-1 · rot^T · (p - c)
            let mut inv = [[0.; 3]; 3];
            for i in 0..3 {
                for j in 0..3 {
                    inv[i][j] = rot[j][i] / e.r[i];
                }
            }
            Prep { c, inv, rot, r: e.r, col: e.col, spec: e.spec }
        })
        .collect();
    let fov: f32 = 0.56;
    let tan = (fov / 2.0).tan();
    let aspect = w as f32 / h as f32;
    let light_w: V3 = norm3([-0.45, 0.8, 0.75]);
    let ss = 2usize; // sur-échantillonnage 2×2
    let mut acc = vec![[0f32; 4]; w * h];
    for py in 0..h {
        for px in 0..w {
            let mut sum = [0f32; 4];
            for sy in 0..ss {
                for sx in 0..ss {
                    let fx = (px as f32 + (sx as f32 + 0.5) / ss as f32) / w as f32;
                    let fy = (py as f32 + (sy as f32 + 0.5) / ss as f32) / h as f32;
                    let d = norm3([(2.0 * fx - 1.0) * aspect * tan, (1.0 - 2.0 * fy) * tan, -1.0]);
                    // plus proche intersection
                    let mut best_t = f32::MAX;
                    let mut best: Option<usize> = None;
                    for (i, e) in prep.iter().enumerate() {
                        // origine = (0,0,0) en espace vue
                        let o = [-e.c[0], -e.c[1], -e.c[2]];
                        let ol = mulinv(&e.inv, o);
                        let dl = mulinv(&e.inv, d);
                        let a = dot(dl, dl);
                        let b = dot(ol, dl);
                        let c = dot(ol, ol) - 1.0;
                        let disc = b * b - a * c;
                        if disc < 0.0 {
                            continue;
                        }
                        let t = (-b - disc.sqrt()) / a;
                        if t > 0.0 && t < best_t {
                            best_t = t;
                            best = Some(i);
                        }
                    }
                    if let Some(i) = best {
                        let e = &prep[i];
                        let p = [d[0] * best_t, d[1] * best_t, d[2] * best_t];
                        let rel = [p[0] - e.c[0], p[1] - e.c[1], p[2] - e.c[2]];
                        // normale (espace local → vue) : rot · (S^-2 · rot^T · rel)
                        let loc = mvt(&e.rot, rel);
                        let g = [loc[0] / (e.r[0] * e.r[0]), loc[1] / (e.r[1] * e.r[1]), loc[2] / (e.r[2] * e.r[2])];
                        let nv = norm3(mv(&e.rot, g));
                        let nw = mvt(&rv, nv); // normale monde (vue = rv · monde)
                        let dl = dot(nw, light_w).max(0.0);
                        let hh = norm3([light_w[0], light_w[1], light_w[2] + 1.0]);
                        let sp = dot(nw, hh).max(0.0).powf(36.0) * e.spec;
                        let rim = (1.0 - nw[2].max(0.0)).powi(3) * 0.10;
                        let low = smooth(0.0, -0.9, nw[1]) * 0.10;
                        let mut c = [0f32; 3];
                        for k in 0..3 {
                            c[k] = (e.col[k] * (0.52 + 0.55 * dl) + sp + rim - e.col[k] * low).clamp(0.0, 1.0);
                        }
                        sum[0] += c[0];
                        sum[1] += c[1];
                        sum[2] += c[2];
                        sum[3] += 1.0;
                    }
                }
            }
            acc[py * w + px] = sum;
        }
    }
    let n = (ss * ss) as f32;
    let mut rgba = vec![0u8; w * h * 4];
    for (i, s) in acc.iter().enumerate() {
        if s[3] > 0.0 {
            rgba[i * 4] = (s[0] / s[3] * 255.0) as u8;
            rgba[i * 4 + 1] = (s[1] / s[3] * 255.0) as u8;
            rgba[i * 4 + 2] = (s[2] / s[3] * 255.0) as u8;
            rgba[i * 4 + 3] = (s[3] / n * 255.0) as u8;
        }
    }
    Image { w, h, rgba }
}

fn mulinv(m: &[V3; 3], v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm3(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------- personnalité de la mascotte ----------
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Toute interaction (clic, frappe, défilement…) : réveille et relance les minuteries.
    Activity,
    /// Clic sur le panda
    Click,
    /// Position du curseur relative au panda, en unités de ~1 = bord de l'écran
    Pointer { x: f32, y: f32, near: bool },
}

pub struct Mascot {
    pub pose: Pose,
    pub bubble: Option<String>,
    bubble_left: f32,
    t: f32,
    sleeping: bool,
    yawn_left: f32,
    grimace_left: f32,
    catch_left: f32,
    happy_left: f32,
    walk_left: f32,
    pub side_right: bool,
    since_activity: f32,
    since_roam: f32,
    yawned: bool,
    blink_at: f32,
    blink_end: f32,
    next_grimace: f32,
    last_catch: f32,
    since_pointer: f32,
    tgt_x: f32,
    tgt_y: f32,
    rng: u64,
    greeted: bool,
    hour: u32,
}

const GREETINGS: &[&str] = &[
    "Coucou !", "Je m’ennuie…", "Tu bosses ?", "*bâille*", "Miam, du bambou !", "Zzz…",
    "Alors, ces notes ?", "Tu as pensé à sauvegarder ?", "Attrape !",
];

impl Mascot {
    pub fn new(seed: u64, hour: u32) -> Mascot {
        Mascot {
            pose: Pose::default(),
            bubble: None,
            bubble_left: 0.,
            t: 0.,
            sleeping: false,
            yawn_left: 0.,
            grimace_left: 0.,
            catch_left: 0.,
            happy_left: 0.,
            walk_left: 0.,
            side_right: false,
            since_activity: 0.,
            since_roam: 0.,
            yawned: false,
            blink_at: 1.5,
            blink_end: 0.,
            next_grimace: 18.,
            last_catch: -10.,
            since_pointer: 99.,
            tgt_x: 0.,
            tgt_y: 0.,
            rng: seed.max(1),
            greeted: false,
            hour,
        }
    }
    fn rnd(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % 10_000) as f32 / 10_000.0
    }
    fn say(&mut self, s: &str, dur: f32) {
        self.bubble = Some(s.to_string());
        self.bubble_left = dur;
    }
    pub fn is_sleeping(&self) -> bool {
        self.sleeping
    }
    pub fn is_walking(&self) -> bool {
        self.walk_left > 0.0
    }

    fn wake(&mut self) {
        if self.sleeping {
            self.sleeping = false;
            self.say("Oh ! Tu es là !", 1.8);
        }
        self.happy_left = 0.9;
    }

    pub fn event(&mut self, e: Event) {
        match e {
            Event::Activity => {
                self.wake();
                self.since_activity = 0.;
                self.since_roam = 0.;
                self.yawned = false;
            }
            Event::Click => {
                self.event(Event::Activity);
                if self.rnd() < 0.5 {
                    let i = (self.rnd() * GREETINGS.len() as f32) as usize % GREETINGS.len();
                    self.say(GREETINGS[i], 2.2);
                } else {
                    self.say("Oh là là !", 1.5);
                    if !self.sleeping {
                        self.grimace_left = 1.2;
                    }
                }
            }
            Event::Pointer { x, y, near } => {
                if self.sleeping {
                    return;
                }
                self.tgt_x = x.clamp(-1., 1.);
                self.tgt_y = y.clamp(-1., 1.);
                self.since_pointer = 0.;
                if near && self.t - self.last_catch > 1.5 {
                    self.last_catch = self.t;
                    self.catch_left = 0.5;
                    self.say("Attrape !", 1.4);
                }
            }
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.t += dt;
        let dtc = dt.min(0.1);
        self.since_activity += dtc;
        self.since_roam += dtc;
        self.since_pointer += dtc;
        if !self.greeted && self.t > 1.2 {
            self.greeted = true;
            let s = if self.hour >= 18 || self.hour < 4 { "Bonsoir, je suis Bambou !" } else { "Bonjour, je m’appelle Bambou !" };
            self.say(s, 4.5);
        }
        // minuteries d'inactivité (7 s balade, 10 s bâillement, 30 s sommeil)
        if !self.sleeping {
            if self.since_roam > 7. && self.walk_left <= 0. {
                self.since_roam = 0.;
                self.side_right = !self.side_right;
                self.walk_left = 2.9;
                let s = if self.side_right { "Je vais faire un tour par là !" } else { "Je reviens par ici !" };
                self.say(s, 2.4);
            }
            if self.since_activity > 10. && !self.yawned {
                self.yawned = true;
                self.yawn_left = 1.2;
                self.say("*bâille*", 1.5);
            }
            if self.since_activity > 30. {
                self.sleeping = true;
                self.yawn_left = 0.;
                self.grimace_left = 0.;
                self.catch_left = 0.;
                self.say("Zzz…", 2.5);
            }
            if self.t > self.next_grimace {
                self.next_grimace += 18.;
                if self.rnd() < 0.35 {
                    self.grimace_left = 1.2;
                }
            }
        }
        for v in [&mut self.yawn_left, &mut self.grimace_left, &mut self.catch_left, &mut self.happy_left, &mut self.walk_left, &mut self.bubble_left] {
            if *v > 0. {
                *v = (*v - dtc).max(0.);
            }
        }
        if self.bubble_left <= 0. {
            self.bubble = None;
        }
        // curseur oublié → regard au centre
        if self.since_pointer > 4.5 {
            self.tgt_x = 0.;
            self.tgt_y = 0.;
        }
        // ---- pose ----
        let t = self.t;
        let (sl, y, g, c, h, wk) = (self.sleeping, self.yawn_left > 0., self.grimace_left > 0., self.catch_left > 0., self.happy_left > 0., self.walk_left > 0.);
        let k = 1.0 - (-dtc * 8.0).exp();
        let p = &mut self.pose;
        let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k;
        p.look_x = lerp(p.look_x, if sl { 0. } else { self.tgt_x }, k);
        p.look_y = lerp(p.look_y, if sl { 0. } else { self.tgt_y }, k);
        let mut yaw = p.look_x * 0.55;
        let mut pitch = p.look_y * 0.35;
        let mut roll = 0.0;
        if sl {
            pitch = -0.62;
            roll = 0.12;
        }
        if y {
            pitch = 0.28;
        }
        if g {
            roll = (t * 18.0).sin() * 0.12;
        }
        if c {
            yaw = p.look_x * 0.7;
        }
        p.yaw = lerp(p.yaw, yaw, k);
        p.pitch = lerp(p.pitch, pitch, k);
        p.roll = lerp(p.roll, roll, k);
        // clignement
        let mut blink_t = 0.;
        if sl {
            blink_t = 1.;
        } else {
            if t > self.blink_at {
                self.blink_end = t + 0.16;
                self.blink_at = t + 2.2 + self.rng_f() * 3.0;
            }
            if t < self.blink_end {
                blink_t = 1.;
            }
        }
        let p = &mut self.pose;
        p.blink = lerp(p.blink, blink_t, 1.0 - (-dtc * 30.0).exp());
        p.mouth = lerp(p.mouth, if y { 1. } else { 0. }, 1.0 - (-dtc * 14.0).exp());
        let mut al = -0.2 + (t * 1.6).sin() * 0.03;
        let mut ar = 0.2 - (t * 1.6).sin() * 0.03;
        if c {
            al = -2.15 + (t * 16.0).sin() * 0.28;
        }
        if h {
            ar = 2.1 + (t * 18.0).sin() * 0.3;
        }
        let ka = 1.0 - (-dtc * 14.0).exp();
        p.arm_l = lerp(p.arm_l, al, ka);
        p.arm_r = lerp(p.arm_r, ar, ka);
        let mut bob = 0.;
        if wk {
            bob = (t * 9.2).sin().abs() * 0.14;
        }
        if h {
            bob = (t * 10.0).sin().abs() * 0.12;
        }
        p.bob = lerp(p.bob, bob, 1.0 - (-dtc * 20.0).exp());
        p.body_roll = if wk { (t * 9.2).sin() * 0.06 } else { 0. };
        p.breath = 1.0 + (t * if sl { 1.4 } else { 2.2 }).sin() * if sl { 0.028 } else { 0.014 };
        p.lift_l = if wk { (t * 9.2).sin().max(0.) * 0.13 } else { 0. };
        p.lift_r = if wk { (-(t * 9.2).sin()).max(0.) * 0.13 } else { 0. };
        let _ = PI;
    }
    fn rng_f(&mut self) -> f32 {
        self.rnd()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_panda() {
        let img = render(&Pose::default(), 120, 132);
        let opaque = img.rgba.chunks(4).filter(|p| p[3] > 200).count();
        assert!(opaque > 120 * 132 / 4, "le panda doit occuper une bonne part de l'image");
        // coins transparents
        assert_eq!(img.rgba[3], 0);
        let dark = img.rgba.chunks(4).filter(|p| p[3] > 200 && p[0] < 60).count();
        let light = img.rgba.chunks(4).filter(|p| p[3] > 200 && p[0] > 200).count();
        assert!(dark > 200 && light > 1500, "taches noires et corps blanc attendus");
    }

    #[test]
    fn sleeps_after_inactivity_and_wakes_on_click() {
        let mut m = Mascot::new(7, 10);
        for _ in 0..(32 * 20) {
            m.tick(0.05);
        }
        assert!(m.is_sleeping());
        m.event(Event::Click);
        assert!(!m.is_sleeping());
    }

    #[test]
    fn greets_and_roams() {
        let mut m = Mascot::new(3, 20);
        for _ in 0..40 {
            m.tick(0.05);
        }
        assert!(m.bubble.as_deref().unwrap_or("").contains("Bonsoir"));
        let mut walked = false;
        for _ in 0..(9 * 20) {
            m.tick(0.05);
            walked |= m.is_walking();
        }
        assert!(walked);
    }
}
