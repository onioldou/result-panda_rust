//! Modèle de données. Le JSON est compatible avec la version web
//! (`{"app":"composition-cm1","version":2,"data":{...}}`).
use crate::text::*;
use serde::de::{self, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const MAX_SHEETS: usize = 20;
pub const MAX_STUDENTS: usize = 200;
pub const MAX_SUBJECTS: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Subject {
    #[serde(default)]
    pub n: String,
    #[serde(default, deserialize_with = "de_f64")]
    pub max: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Student {
    #[serde(default)]
    pub nom: String,
    #[serde(default = "sexe_f")]
    pub sexe: String,
    #[serde(default)]
    pub abs: bool,
    #[serde(default, with = "notes_serde")]
    pub notes: Vec<Option<f64>>,
}

fn sexe_f() -> String {
    "F".into()
}

impl Student {
    pub fn new(nb_subjects: usize) -> Self {
        Student { nom: String::new(), sexe: "F".into(), abs: false, notes: vec![None; nb_subjects] }
    }
    pub fn has_note(&self) -> bool {
        self.notes.iter().any(|n| n.is_some())
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Sign {
    #[serde(default)]
    pub maitre: String,
    #[serde(default)]
    pub directeur: String,
    #[serde(default, deserialize_with = "de_f64")]
    pub dx: f64,
    #[serde(default, deserialize_with = "de_f64")]
    pub dy: f64,
    #[serde(default, deserialize_with = "de_f64")]
    pub nx: f64,
    #[serde(default, deserialize_with = "de_f64")]
    pub ny: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Sheet {
    #[serde(default = "compo_default")]
    pub compo: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub subjects: Vec<Subject>,
    #[serde(default)]
    pub students: Vec<Student>,
    #[serde(default)]
    pub sign: Sign,
    #[serde(default, rename = "showRecap")]
    pub show_recap: bool,
    #[serde(default, rename = "showSign")]
    pub show_sign: bool,
    #[serde(default)]
    pub collapsed: bool,
}

fn compo_default() -> String {
    "1".into()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Meta {
    #[serde(default)]
    pub drena: String,
    #[serde(default)]
    pub iepp: String,
    #[serde(default)]
    pub ecole: String,
    #[serde(default)]
    pub secteur: String,
    #[serde(default)]
    pub annee: String,
    #[serde(default)]
    pub classe: String,
    #[serde(default)]
    pub conseiller: String,
    #[serde(default, deserialize_with = "de_f64")]
    pub seuil: f64,
    #[serde(default = "twenty", rename = "moyMax", deserialize_with = "de_f64")]
    pub moy_max: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titre: Option<String>,
    #[serde(default, rename = "effManual")]
    pub eff_manual: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effectif: Option<Value>,
    #[serde(default)]
    pub lab: BTreeMap<String, String>,
}

fn twenty() -> f64 {
    20.0
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AppState {
    pub meta: Meta,
    #[serde(default)]
    pub cur: usize,
    pub sheets: Vec<Sheet>,
}

pub fn default_subjects() -> Vec<Subject> {
    [("EXPL.T", 50.0), ("EVEIL", 50.0), ("DICTÉE", 20.0), ("MATH", 50.0)]
        .iter()
        .map(|(n, m)| Subject { n: (*n).into(), max: *m })
        .collect()
}

/// Catalogue de matières proposées dans le menu « Matières ».
pub fn catalog() -> Vec<Subject> {
    [
        ("EXPL.T", 50.0), ("EVEIL", 50.0), ("DICTÉE", 20.0), ("MATH", 50.0), ("ÉCRIT", 20.0),
        ("COPIE", 20.0), ("EXP.ÉCR", 20.0), ("LECT", 20.0), ("EDHC", 20.0), ("FRAN", 50.0),
        ("GRAM", 20.0), ("CONJ", 20.0), ("ORTHO", 20.0), ("VOCAB", 20.0), ("CALCUL", 20.0),
        ("PROBL", 20.0), ("GÉOM", 20.0), ("HIST", 20.0), ("GÉO", 20.0), ("SC.", 20.0),
        ("ANGLAIS", 20.0), ("EPS", 20.0), ("ARTS", 20.0),
    ]
    .iter()
    .map(|(n, m)| Subject { n: (*n).into(), max: *m })
    .collect()
}

impl Sheet {
    /// Feuille d'exemple (identique à la version web).
    pub fn sample() -> Sheet {
        let s: [(&str, &str, [f64; 4]); 11] = [
            ("DOUMBIA FANTA", "F", [38., 40., 13., 31.]),
            ("ZALLE FATOUMATA", "F", [31., 40., 13., 36.]),
            ("KONDE DJENEBA", "F", [34., 36., 12., 35.]),
            ("COULIBALY KINDANA", "M", [30., 30., 11., 44.]),
            ("COULIBALY BERE ABELLE", "F", [31., 27., 11., 42.]),
            ("COULIBALY ABOU", "M", [28., 31., 9., 27.]),
            ("KONATE DRAMANE", "M", [29., 22., 8., 31.]),
            ("YEO N’GANZELE", "F", [26., 28., 7., 24.]),
            ("KONE FANTA", "F", [29., 24., 8., 23.]),
            ("YEO N’GANZANA", "M", [18., 25., 10., 30.]),
            ("TRAORE MARIAM", "F", [31., 21., 9., 21.]),
        ];
        Sheet {
            compo: "1".into(),
            date: String::new(),
            subjects: default_subjects(),
            students: s
                .iter()
                .map(|(n, x, v)| Student {
                    nom: (*n).into(),
                    sexe: (*x).into(),
                    abs: false,
                    notes: v.iter().map(|f| Some(*f)).collect(),
                })
                .collect(),
            sign: Sign::default(),
            show_recap: false,
            show_sign: false,
            collapsed: false,
        }
    }

    pub fn new_empty(compo: &str, subjects: Vec<Subject>) -> Sheet {
        Sheet { compo: compo.into(), date: String::new(), subjects, students: vec![], sign: Sign::default(), show_recap: false, show_sign: false, collapsed: false }
    }

    pub fn add_students(&mut self, n: usize) {
        for _ in 0..n {
            if self.students.len() >= MAX_STUDENTS {
                break;
            }
            self.students.push(Student::new(self.subjects.len()));
        }
    }

    /// Ajoute une matière (avec une colonne de notes vide pour chaque élève).
    pub fn add_subject(&mut self, name: &str, max: f64) -> bool {
        let key = name.trim().to_uppercase();
        if key.is_empty() || self.subjects.len() >= MAX_SUBJECTS {
            return false;
        }
        if self.subjects.iter().any(|s| s.n.trim().to_uppercase() == key) {
            return false;
        }
        self.subjects.push(Subject { n: clean_text(name.trim(), 12), max: max.clamp(1.0, 1000.0) });
        for s in &mut self.students {
            s.notes.push(None);
        }
        true
    }

    pub fn remove_subject(&mut self, idx: usize) {
        if idx < self.subjects.len() {
            self.subjects.remove(idx);
            for s in &mut self.students {
                if idx < s.notes.len() {
                    s.notes.remove(idx);
                }
            }
        }
    }
}

impl AppState {
    pub fn new_default() -> AppState {
        let mut lab = BTreeMap::new();
        lab.clear();
        AppState {
            meta: Meta {
                drena: "BOUNDIALI".into(),
                iepp: "BOUNDIALI 2".into(),
                ecole: "PONONDOUGOU 2".into(),
                secteur: "SIEMPURGO 2".into(),
                annee: "2025-2026".into(),
                classe: "CM1".into(),
                conseiller: "M. KOUYATE".into(),
                seuil: 10.0,
                moy_max: 20.0,
                titre: None,
                eff_manual: false,
                effectif: None,
                lab,
            },
            cur: 0,
            sheets: vec![Sheet::sample()],
        }
    }

    /// Remet l'état dans des bornes valides (équivalent de `sanitizeState`).
    pub fn sanitize(&mut self) {
        if self.sheets.is_empty() {
            *self = AppState::new_default();
            return;
        }
        self.sheets.truncate(MAX_SHEETS);
        for sh in &mut self.sheets {
            if sh.subjects.is_empty() {
                sh.subjects = default_subjects();
            }
            sh.subjects.truncate(MAX_SUBJECTS);
            for m in &mut sh.subjects {
                m.max = m.max.clamp(0.0, 1000.0);
                m.n = clean_text(if m.n.is_empty() { "MAT" } else { &m.n }, 40);
            }
            sh.students.truncate(MAX_STUDENTS);
            let ns = sh.subjects.len();
            for x in &mut sh.students {
                x.nom = clean_text(&x.nom, 120);
                x.sexe = if x.sexe == "M" { "M".into() } else { "F".into() };
                x.notes.resize(ns, None);
                for n in &mut x.notes {
                    if let Some(v) = n {
                        *v = v.clamp(0.0, 1000.0);
                    }
                }
            }
            sh.sign.maitre = clean_text(&sh.sign.maitre, 80);
            sh.sign.directeur = clean_text(&sh.sign.directeur, 80);
            sh.compo = clean_text(&sh.compo, 10);
            if sh.compo.is_empty() {
                sh.compo = "1".into();
            }
            sh.date = sh.date.chars().take(10).collect();
        }
        self.cur = self.cur.min(self.sheets.len() - 1);
        let m = &mut self.meta;
        m.moy_max = if m.moy_max.round() >= 1.0 { m.moy_max.round().clamp(1.0, 100.0) } else { 20.0 };
        if m.seuil <= 0.0 {
            m.seuil = m.moy_max / 2.0;
        }
        m.seuil = m.seuil.clamp(0.0, m.moy_max);
        for f in [&mut m.drena, &mut m.iepp, &mut m.ecole, &mut m.secteur, &mut m.annee, &mut m.classe, &mut m.conseiller] {
            *f = clean_text(f, 200);
        }
    }

    /// Change la « moyenne sur » (20, 10…) et rééchelonne le seuil.
    pub fn set_moy_max(&mut self, v: f64) {
        let nv = v.round();
        if !(1.0..=100.0).contains(&nv) || nv == self.meta.moy_max {
            return;
        }
        let old = self.meta.moy_max;
        self.meta.seuil = ((self.meta.seuil * nv / old).clamp(0.0, nv) * 100.0).round() / 100.0;
        self.meta.moy_max = nv;
    }

    // ----- sauvegarde -----
    pub fn to_backup_json(&self, iso_date: &str) -> String {
        serde_json::json!({"app":"composition-cm1","version":2,"date":iso_date,"data":self}).to_string()
    }

    /// Lit une sauvegarde (fichier de la version web ou de cette application).
    pub fn from_backup_text(txt: &str) -> Result<AppState, String> {
        if txt.len() > 10 * 1024 * 1024 {
            return Err("Fichier trop volumineux (max 10 Mo).".into());
        }
        let i = txt.find('{').ok_or("Ce contenu n’est pas une sauvegarde valide.")?;
        let j = txt.rfind('}').ok_or("Ce contenu n’est pas une sauvegarde valide.")?;
        if j < i {
            return Err("Ce contenu n’est pas une sauvegarde valide.".into());
        }
        let v: Value = serde_json::from_str(&txt[i..=j]).map_err(|_| "Ce contenu n’est pas une sauvegarde valide.".to_string())?;
        if v.get("app").and_then(|a| a.as_str()) != Some("composition-cm1") {
            return Err("Ce contenu n’est pas une sauvegarde de cette application.".into());
        }
        let mut st: AppState = serde_json::from_value(v.get("data").cloned().unwrap_or(Value::Null))
            .map_err(|_| "Sauvegarde illisible.".to_string())?;
        if st.sheets.is_empty() {
            return Err("Sauvegarde vide.".into());
        }
        st.sanitize();
        Ok(st)
    }
}

// ---------- (dé)sérialisation tolérante ----------
fn de_f64<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => parse_num(&s).unwrap_or(0.0),
        _ => 0.0,
    })
}

mod notes_serde {
    use super::*;
    pub fn serialize<S: Serializer>(v: &[Option<f64>], s: S) -> Result<S::Ok, S::Error> {
        let arr: Vec<Value> = v
            .iter()
            .map(|o| match o {
                None => Value::String(String::new()),
                Some(x) => serde_json::Number::from_f64(*x).map(Value::Number).unwrap_or(Value::String(String::new())),
            })
            .collect();
        Value::Array(arr).serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Option<f64>>, D::Error> {
        let v = Value::deserialize(d)?;
        match v {
            Value::Array(a) => Ok(a
                .into_iter()
                .map(|x| match x {
                    Value::Number(n) => n.as_f64(),
                    Value::String(s) => parse_num(&s),
                    _ => None,
                })
                .collect()),
            Value::Null => Ok(vec![]),
            _ => Err(de::Error::custom("notes: tableau attendu")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_roundtrip() {
        let st = AppState::new_default();
        let js = st.to_backup_json("2026-01-01T00:00:00Z");
        let back = AppState::from_backup_text(&js).unwrap();
        assert_eq!(back.sheets[0].students.len(), 11);
        assert_eq!(back.sheets[0].students[0].notes[0], Some(38.0));
    }
    #[test]
    fn web_backup_compat() {
        let web = r#"coucou {"app":"composition-cm1","version":2,"date":"x","data":{"meta":{"classe":"CM1","seuil":10,"moyMax":20},"cur":0,"sheets":[{"compo":"2","subjects":[{"n":"MATH","max":50}],"students":[{"nom":"A B","sexe":"M","abs":false,"notes":[""]},{"nom":"C D","notes":["12.5"]}],"sign":{"maitre":"","directeur":""}}]}} fin"#;
        let st = AppState::from_backup_text(web).unwrap();
        assert_eq!(st.sheets[0].compo, "2");
        assert_eq!(st.sheets[0].students[0].notes, vec![None]);
        assert_eq!(st.sheets[0].students[1].notes, vec![Some(12.5)]);
        assert_eq!(st.sheets[0].students[1].sexe, "F");
    }
    #[test]
    fn bad_backup() {
        assert!(AppState::from_backup_text("{\"app\":\"autre\"}").is_err());
        assert!(AppState::from_backup_text("rien").is_err());
    }
}
