//! Import de listes d'élèves (texte collé, CSV, TSV, texte OCR…).
//! Port fidèle de `parseTable` / `cleanName` de la version web.
use crate::text::*;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashSet;

const TITLE_WORDS: &[&str] = &[
    "composition", "resultats", "classe", "tableau", "recapitulatif", "garcons", "filles", "total",
    "presents", "admis", "d'admis", "echec", "d'echec", "maitre", "directeur", "charge", "cours",
    "drena", "iepp", "ecole", "secteur", "annee", "effectif", "conseiller", "liste", "provisoire",
    "moyenne", "admission", "expl", "eveil", "dictee", "math", "ajouter", "sexe", "nom", "prenom", "prenoms",
];
const SEXE_WORDS: &[&str] = &["m", "f", "masculin", "feminin", "garcon", "fille", "homme", "femme"];

static RE_AJOUTER: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\bajouter\b").unwrap());
static RE_RANKWORD: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(er|ieme|eme|e|1er|2ieme|3ieme|4ieme|5ieme|\d+)$").unwrap());
static RE_TITLE_NUM: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(n|du|jj|mm|aaaa|er|ieme|\d+)$").unwrap());
static RE_LEAD: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[\s\-–—•*·●▪►>]+").unwrap());
static RE_NUMPFX: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\(?\d{1,3}\)?\s*[.)\-–:]\s*").unwrap());
static RE_NUMSP: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\d{1,3}\s+(\D)").unwrap());
static RE_BADCH: Lazy<Regex> = Lazy::new(|| Regex::new(r"[^\p{L}\p{M}\s'’\-\.]").unwrap());
static RE_WS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s+").unwrap());
static RE_EDGE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[\s.\-|]+|[\s.\-|]+$").unwrap());
static RE_SUFFIX: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\s+(IÈME|IEME|ÈME|EME|ER|E)\s*$").unwrap());
static RE_BAD_NAME: Lazy<Regex> = Lazy::new(|| Regex::new(r"[\d|@#$%&*+=<>{}\[\]\\]").unwrap());

fn alnum_only(s: &str) -> String {
    norm(s).chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}
fn alpha_only(s: &str) -> String {
    norm(s).chars().filter(|c| c.is_ascii_lowercase()).collect()
}
fn letters(s: &str) -> usize {
    s.chars().filter(|c| c.is_alphabetic()).count()
}

fn is_title_line(line: &str) -> bool {
    let mut l = norm(line).trim().to_string();
    if l.is_empty() || l.chars().count() < 2 {
        return true;
    }
    l = RE_AJOUTER.replace_all(&l, "").to_string();
    l = RE_WS.replace_all(&l, " ").trim().to_string();
    if l.is_empty() {
        return true;
    }
    if TITLE_WORDS.iter().any(|w| l.contains(w)) {
        return true;
    }
    RE_TITLE_NUM.is_match(&l)
}

pub fn clean_name(raw: &str) -> String {
    let mut s = RE_LEAD.replace(raw, "").to_string();
    s = RE_NUMPFX.replace(&s, "").to_string();
    s = RE_NUMSP.replace(&s, "$1").to_string();
    s = RE_AJOUTER.replace_all(&s, "").to_string().replace('|', " ");
    let words: Vec<&str> = s
        .split_whitespace()
        .filter(|w| {
            let l = alnum_only(w);
            !SEXE_WORDS.contains(&l.as_str()) && !RE_RANKWORD.is_match(&l)
        })
        .filter(|w| letters(w) >= 2)
        .take(4)
        .collect();
    let name = words.join(" ");
    let name = RE_BADCH.replace_all(&name, " ");
    let name = RE_WS.replace_all(&name, " ");
    let name = RE_EDGE.replace_all(&name, "").replace('\'', "’");
    RE_SUFFIX.replace(name.trim(), "").trim().to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedName {
    pub nom: String,
    pub sexe: Option<char>,
}

pub fn parse_table(text: &str) -> Vec<ImportedName> {
    let raw: Vec<String> = text
        .replace('\r', "")
        .split('\n')
        .map(|l| RE_AJOUTER.replace_all(&l.replace('\u{a0}', " "), "").trim().to_string())
        .filter(|l| !l.is_empty() && (l.contains('\t') || l.contains(';') || !is_title_line(l)))
        .collect();
    if raw.is_empty() {
        return vec![];
    }
    // recolle les lignes « M »/« F »/rang isolées à la ligne précédente
    let mut lines: Vec<String> = vec![];
    for l in raw {
        let ln = alpha_only(&l);
        let sexe_only = matches!(ln.as_str(), "m" | "f" | "masculin" | "feminin");
        let rank_only = RE_RANKWORD.is_match(&alnum_only(&l));
        if (sexe_only || rank_only) && !lines.is_empty() {
            let last = lines.last_mut().unwrap();
            last.push(' ');
            last.push_str(&l);
        } else {
            lines.push(l);
        }
    }
    let mut out = vec![];
    let mut seen = HashSet::new();
    for l in &lines {
        // séparateur propre à chaque ligne (tabulation, point-virgule ou virgule)
        let sep: Option<char> = if l.contains('\t') {
            Some('\t')
        } else if l.contains(';') {
            Some(';')
        } else if l.split(',').count() >= 3 {
            Some(',')
        } else {
            None
        };
        let cells: Vec<String> = match sep {
            Some(c) => l.split(c).map(|x| x.trim().to_string()).collect(),
            None => vec![l.clone()],
        };
        let mut sexe: Option<char> = None;
        let mut rest = vec![];
        for c in &cells {
            let cs = alpha_only(c);
            if sexe.is_none() && matches!(cs.as_str(), "m" | "f" | "masculin" | "feminin") {
                sexe = cs.chars().next().map(|x| x.to_ascii_uppercase());
            } else {
                rest.push(c.clone());
            }
        }
        // sans séparateur : « TRAORE MARIAM F » → on lit le dernier mot
        if sexe.is_none() {
            if let Some(last) = rest.join(" ").split_whitespace().last() {
                let cs = alpha_only(last);
                if matches!(cs.as_str(), "m" | "f" | "masculin" | "feminin") {
                    sexe = cs.chars().next().map(|x| x.to_ascii_uppercase());
                }
            }
        }
        let valid = |n: &str| -> bool {
            let wc = n.split_whitespace().count();
            !n.is_empty() && letters(n) >= 3 && (2..=4).contains(&wc) && !RE_BAD_NAME.is_match(n) && !is_title_line(n)
        };
        // plusieurs colonnes : on prend la première cellule qui ressemble à un nom
        let name = if rest.len() > 1 {
            rest.iter().map(|c| clean_name(c)).find(|n| valid(n)).unwrap_or_else(|| clean_name(&rest.join(" ")))
        } else {
            clean_name(&rest.join(" "))
        };
        if !valid(&name) {
            continue;
        }
        if !seen.insert(norm_name(&name)) {
            continue;
        }
        out.push(ImportedName { nom: clean_text(&name.to_uppercase(), 120), sexe });
    }
    out
}

/// Fusionne des noms importés dans une feuille. Retourne (ajoutés, remplacés).
pub fn apply_import(sh: &mut crate::model::Sheet, names: &[(String, Option<char>)]) -> (usize, usize) {
    let (mut added, mut replaced) = (0, 0);
    for (n, sx) in names {
        let nom = RE_WS.replace_all(n.trim(), " ").to_uppercase();
        if nom.is_empty() {
            continue;
        }
        let key = norm_name(&nom);
        if let Some(s) = sh.students.iter_mut().find(|s| norm_name(&s.nom) == key) {
            s.nom = nom;
            if let Some(c) = sx {
                s.sexe = c.to_string();
            }
            replaced += 1;
        } else if sh.students.len() < crate::model::MAX_STUDENTS {
            let mut s = crate::model::Student::new(sh.subjects.len());
            s.nom = clean_text(&nom, 120);
            if let Some(c) = sx {
                s.sexe = c.to_string();
            }
            sh.students.push(s);
            added += 1;
        }
    }
    (added, replaced)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_list() {
        let v = parse_table("1. DOUMBIA FANTA\n2) KONE Moussa M\nComposition n°1\n3 - Yéo N'Ganzele\nAjouter");
        let n: Vec<&str> = v.iter().map(|x| x.nom.as_str()).collect();
        assert_eq!(n, vec!["DOUMBIA FANTA", "KONE MOUSSA", "YÉO N’GANZELE"]);
    }

    #[test]
    fn tab_with_sexe_column() {
        let v = parse_table("DOUMBIA FANTA\tF\nCOULIBALY ABOU\tM\n");
        assert_eq!(v[0].sexe, Some('F'));
        assert_eq!(v[1].sexe, Some('M'));
    }

    #[test]
    fn sexe_on_own_line_and_dups() {
        let v = parse_table("TRAORE MARIAM\nFéminin\nTRAORE MARIAM\nKONE FANTA\n1er");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].sexe, Some('F'));
    }

    #[test]
    fn junk_is_dropped() {
        assert!(parse_table("TOTAL\n12 34\nX\n#### ***").is_empty());
    }

    #[test]
    fn apply_merges() {
        let mut sh = crate::model::Sheet::sample();
        let (a, r) = apply_import(&mut sh, &[("koné fanta".into(), Some('M')), ("Nouveau Eleve".into(), None)]);
        assert_eq!((a, r), (1, 1));
        assert_eq!(sh.students.iter().find(|s| s.nom == "KONÉ FANTA").unwrap().sexe, "M");
        let (a, r) = apply_import(&mut sh, &[("KONE FANTA".into(), None)]);
        assert_eq!((a, r), (0, 1));
    }
}
