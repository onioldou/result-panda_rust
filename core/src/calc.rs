//! Calculs : total, moyenne, rang, récapitulatif, statistiques, comparaison.
use crate::model::*;
use crate::text::*;

#[derive(Clone, Debug, PartialEq)]
pub struct RowCalc {
    pub total: f64,
    pub moy: f64,
    pub has: bool,
    /// 0 = pas de rang (absent ou sans note)
    pub rang: usize,
    pub abs: bool,
    pub admis: bool,
}

impl RowCalc {
    pub fn ranked(&self) -> bool {
        !self.abs && self.has
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SheetCalc {
    pub rows: Vec<RowCalc>,
    pub sum_max: f64,
    pub seuil: f64,
    pub moy_max: f64,
    pub n_abs: usize,
    pub n_present: usize,
}

pub fn seuil_eff(st: &AppState) -> f64 {
    let s = if st.meta.seuil > 0.0 { st.meta.seuil } else { st.meta.moy_max / 2.0 };
    s.clamp(0.0, st.meta.moy_max)
}

pub fn calc_sheet(st: &AppState, sh: &Sheet) -> SheetCalc {
    let sm: f64 = sh.subjects.iter().map(|s| s.max.clamp(0.0, 1000.0)).sum();
    let moy_max = st.meta.moy_max;
    let seuil = seuil_eff(st);
    let mut rows: Vec<RowCalc> = sh
        .students
        .iter()
        .map(|s| {
            let t: f64 = s.notes.iter().flatten().sum();
            let m = if sm > 0.0 { t * moy_max / sm } else { 0.0 };
            RowCalc { total: t, moy: m, has: s.has_note(), rang: 0, abs: s.abs, admis: false }
        })
        .collect();
    let pres: Vec<f64> = rows.iter().filter(|r| r.ranked()).map(|r| r.total).collect();
    for r in &mut rows {
        if r.ranked() {
            r.rang = 1 + pres.iter().filter(|t| **t > r.total).count();
            r.admis = r.moy >= seuil;
        }
    }
    SheetCalc {
        n_abs: sh.students.iter().filter(|s| s.abs).count(),
        n_present: pres.len(),
        rows,
        sum_max: sm,
        seuil,
        moy_max,
    }
}

/// Nombre d'élèves portant un nom.
pub fn named(sh: &Sheet) -> usize {
    sh.students.iter().filter(|s| !s.nom.trim().is_empty()).count()
}

// ---------- tableau récapitulatif ----------
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Group {
    pub eff: usize,
    pub pres: usize,
    pub admis: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recap {
    pub garcons: Group,
    pub filles: Group,
    pub total: Group,
}

pub fn recap(sh: &Sheet, c: &SheetCalc) -> Recap {
    let mut g = Group::default();
    let mut f = Group::default();
    for (s, r) in sh.students.iter().zip(&c.rows) {
        if s.nom.trim().is_empty() {
            continue;
        }
        let x = if s.sexe == "M" { &mut g } else { &mut f };
        x.eff += 1;
        if r.ranked() {
            x.pres += 1;
            if r.admis {
                x.admis += 1;
            }
        }
    }
    let t = Group { eff: g.eff + f.eff, pres: g.pres + f.pres, admis: g.admis + f.admis };
    Recap { garcons: g, filles: f, total: t }
}

/// 6 lignes du récapitulatif : (libellé, garçons, filles, total)
pub fn recap_lines(r: &Recap) -> Vec<(String, String, String, String)> {
    let gs = [r.garcons, r.filles, r.total];
    let line = |label: &str, f: &dyn Fn(&Group) -> String| {
        (label.to_string(), f(&gs[0]), f(&gs[1]), f(&gs[2]))
    };
    vec![
        line("EFFECTIF", &|g| g.eff.to_string()),
        line("PRÉSENTS", &|g| g.pres.to_string()),
        line("ADMIS", &|g| g.admis.to_string()),
        line("% D’ADMIS", &|g| pct(g.admis as f64, g.pres as f64)),
        line("ÉCHEC", &|g| (g.pres - g.admis).to_string()),
        line("% D’ÉCHEC", &|g| pct((g.pres - g.admis) as f64, g.pres as f64)),
    ]
}

// ---------- statistiques par matière ----------
#[derive(Clone, Debug, PartialEq)]
pub struct SubjectStat {
    pub name: String,
    pub max: f64,
    pub n: usize,
    pub moy: f64,
    pub reussite_pct: f64,
    /// 0–25 %, 25–50 %, 50–75 %, 75–100 %
    pub buckets: [usize; 4],
}

pub fn subject_stats(sh: &Sheet) -> Vec<SubjectStat> {
    sh.subjects
        .iter()
        .enumerate()
        .map(|(j, m)| {
            let max = if m.max.clamp(0.0, 1000.0) == 0.0 { 1.0 } else { m.max.clamp(0.0, 1000.0) };
            let vals: Vec<f64> = sh
                .students
                .iter()
                .filter(|s| !s.abs)
                .filter_map(|s| s.notes.get(j).copied().flatten())
                .map(|v| v.clamp(0.0, max))
                .collect();
            let n = vals.len();
            let moy = if n > 0 { vals.iter().sum::<f64>() / n as f64 } else { 0.0 };
            let reu = vals.iter().filter(|v| **v >= max * 0.5).count();
            let mut b = [0usize; 4];
            for v in &vals {
                let r = v / max;
                let k = if r < 0.25 { 0 } else if r < 0.5 { 1 } else if r < 0.75 { 2 } else { 3 };
                b[k] += 1;
            }
            SubjectStat {
                name: m.n.clone(),
                max,
                n,
                moy,
                reussite_pct: if n > 0 { reu as f64 / n as f64 * 100.0 } else { 0.0 },
                buckets: b,
            }
        })
        .collect()
}

// ---------- comparaison d'élèves ----------
#[derive(Clone, Debug, PartialEq)]
pub struct CmpCol {
    pub nom: String,
    pub fille: bool,
    /// valeurs textuelles par ligne
    pub cells: Vec<String>,
    pub decision: String,
    pub admis: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub labels: Vec<String>,
    pub cols: Vec<CmpCol>,
    /// pour chaque ligne, indices des colonnes « meilleures »
    pub best: Vec<Vec<usize>>,
    pub resume: String,
    pub evolution: Vec<String>,
}

pub fn find_sheet<'a>(st: &'a AppState, compo: &str) -> Option<&'a Sheet> {
    let c = compo.trim();
    if c.is_empty() {
        return None;
    }
    st.sheets.iter().find(|s| s.compo.trim() == c)
}

pub fn compare(st: &AppState, sh: &Sheet, picks: &[usize]) -> Option<Comparison> {
    let picks: Vec<usize> = picks.iter().copied().filter(|i| *i < sh.students.len()).collect();
    if picks.is_empty() {
        return None;
    }
    let c = calc_sheet(st, sh);
    let np = c.n_present;
    let mut labels: Vec<String> = vec!["Sexe".into()];
    for m in &sh.subjects {
        labels.push(m.n.clone());
    }
    labels.extend(["Total".into(), "Moyenne".into(), "Rang".into()]);
    let mut cols: Vec<CmpCol> = vec![];
    let mut nums: Vec<Vec<Option<f64>>> = vec![vec![None; picks.len()]; labels.len()];
    for (ci, &i) in picks.iter().enumerate() {
        let s = &sh.students[i];
        let r = &c.rows[i];
        let na = s.abs || !r.has;
        let mut cells = vec![if s.sexe == "F" { "Fille".to_string() } else { "Garçon".to_string() }];
        for (j, m) in sh.subjects.iter().enumerate() {
            let n = s.notes.get(j).copied().flatten();
            cells.push(if s.abs {
                "–".into()
            } else {
                format!("{} / {}", n.map(num_fr).unwrap_or_else(|| "–".into()), num_fr(m.max))
            });
            nums[1 + j][ci] = if s.abs { None } else { Some(n.unwrap_or(0.0)) };
        }
        let k = sh.subjects.len();
        let dash = |abs: bool| if abs { "ABS".to_string() } else { "–".to_string() };
        cells.push(if na { dash(s.abs) } else { format!("{} / {}", f2_trim(r.total), num_fr(c.sum_max)) });
        cells.push(if na { dash(s.abs) } else { format!("{} / {}", f2(r.moy), num_fr(c.moy_max)) });
        cells.push(if na { "–".into() } else { format!("{} sur {}", rk(r.rang), np) });
        if !na {
            nums[1 + k][ci] = Some(r.total);
            nums[2 + k][ci] = Some(r.moy);
            nums[3 + k][ci] = Some(-(r.rang as f64));
        }
        let (decision, admis) = if s.abs {
            ("Absent(e)".to_string(), None)
        } else if !r.has {
            ("–".to_string(), None)
        } else if r.admis {
            ("Admis(e)".to_string(), Some(true))
        } else {
            ("Échec".to_string(), Some(false))
        };
        cols.push(CmpCol { nom: s.nom.clone(), fille: s.sexe == "F", cells, decision, admis });
    }
    let best: Vec<Vec<usize>> = nums
        .iter()
        .map(|row| {
            let vs: Vec<f64> = row.iter().flatten().copied().collect();
            if vs.len() > 1 {
                let mx = vs.iter().cloned().fold(f64::MIN, f64::max);
                let mn = vs.iter().cloned().fold(f64::MAX, f64::min);
                if mx != mn {
                    return row.iter().enumerate().filter(|(_, v)| **v == Some(mx)).map(|(i, _)| i).collect();
                }
            }
            vec![]
        })
        .collect();
    // résumé
    let mut pr: Vec<(usize, f64)> = picks
        .iter()
        .enumerate()
        .filter(|(_, &i)| !sh.students[i].abs && c.rows[i].has)
        .map(|(ci, &i)| (ci, c.rows[i].moy))
        .collect();
    pr.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let resume = if pr.len() > 1 {
        let (top, bot) = (pr[0], pr[pr.len() - 1]);
        let d = top.1 - bot.1;
        if d < 0.005 {
            "Moyennes identiques.".to_string()
        } else {
            format!(
                "Meilleure moyenne : {} ({}){} · écart : {} point(s).",
                cols[top.0].nom,
                f2(top.1),
                if pr.len() > 2 { format!(" · la plus faible : {} ({})", cols[bot.0].nom, f2(bot.1)) } else { String::new() },
                f2(d)
            )
        }
    } else {
        String::new()
    };
    // évolution entre compositions
    let mut evolution = vec![];
    for &i in &picks {
        let key = norm_name(&sh.students[i].nom);
        let mut ev = vec![];
        for x in &st.sheets {
            let cx = calc_sheet(st, x);
            if let Some(j) = x.students.iter().position(|y| norm_name(&y.nom) == key) {
                let r = &cx.rows[j];
                ev.push(format!(
                    "n°{} : {}",
                    x.compo,
                    if x.students[j].abs { "absent(e)".to_string() } else { format!("{} ({})", f2(r.moy), if r.rang > 0 { rk(r.rang) } else { "–".into() }) }
                ));
            }
        }
        if ev.len() > 1 {
            evolution.push(format!("Évolution de {} — {}", sh.students[i].nom, ev.join(" · ")));
        }
    }
    Some(Comparison { labels, cols, best, resume, evolution })
}

/// Propositions d'élèves dont le nom (ou un mot du nom) commence par `typed`.
pub fn suggest(sh: &Sheet, typed: &str) -> Vec<usize> {
    let v = norm(typed.trim());
    if v.is_empty() {
        return vec![];
    }
    sh.students
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let nm = norm(&s.nom);
            !nm.is_empty() && (nm.starts_with(&v) || nm.split(|c: char| c.is_whitespace() || "'’-".contains(c)).any(|w| w.starts_with(&v)))
        })
        .map(|(i, _)| i)
        .collect()
}

// ---------- tris ----------
pub fn sort_by_rank(st: &AppState, sh: &mut Sheet) {
    let c = calc_sheet(st, sh);
    let mut idx: Vec<usize> = (0..sh.students.len()).collect();
    // rang croissant ; sans rang à la fin, dans l'ordre d'origine
    idx.sort_by_key(|&i| (if c.rows[i].rang == 0 { usize::MAX } else { c.rows[i].rang }, i));
    let old = sh.students.clone();
    sh.students = idx.into_iter().map(|i| old[i].clone()).collect();
}

pub fn sort_alpha(sh: &mut Sheet) {
    // les lignes vides à la fin
    sh.students.sort_by(|a, b| {
        let (ea, eb) = (a.nom.trim().is_empty(), b.nom.trim().is_empty());
        ea.cmp(&eb).then_with(|| norm(&a.nom).cmp(&norm(&b.nom)))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> AppState {
        AppState::new_default()
    }

    #[test]
    fn totals_and_ranks_match_web() {
        let s = st();
        let sh = &s.sheets[0];
        let c = calc_sheet(&s, sh);
        assert_eq!(c.sum_max, 170.0);
        // DOUMBIA FANTA : 38+40+13+31 = 122 → 122*20/170
        assert!((c.rows[0].total - 122.0).abs() < 1e-9);
        assert!((c.rows[0].moy - 122.0 * 20.0 / 170.0).abs() < 1e-9);
        assert_eq!(c.rows[0].rang, 1);
        assert!(c.rows[0].admis);
        // YEO N’GANZANA : 18+25+10+30 = 83 → 14,38? (83*20/170=9,76) → échec
        assert!(!c.rows[9].admis);
        assert_eq!(c.n_present, 11);
    }

    #[test]
    fn absent_has_no_rank_and_ties_share() {
        let mut s = st();
        s.sheets[0].students[0].abs = true;
        s.sheets[0].students[1].notes = s.sheets[0].students[2].notes.clone();
        let sh = s.sheets[0].clone();
        let c = calc_sheet(&s, &sh);
        assert_eq!(c.rows[0].rang, 0);
        assert_eq!(c.n_abs, 1);
        assert_eq!(c.rows[1].rang, c.rows[2].rang);
        assert_eq!(c.n_present, 10);
    }

    #[test]
    fn recap_counts() {
        let s = st();
        let sh = &s.sheets[0];
        let c = calc_sheet(&s, sh);
        let r = recap(sh, &c);
        assert_eq!(r.total.eff, 11);
        assert_eq!(r.garcons.eff, 4);
        assert_eq!(r.filles.eff, 7);
        assert_eq!(r.total.pres, 11);
        let l = recap_lines(&r);
        assert_eq!(l.len(), 6);
        assert_eq!(l[0].0, "EFFECTIF");
    }

    #[test]
    fn stats_buckets() {
        let s = st();
        let st = subject_stats(&s.sheets[0]);
        assert_eq!(st.len(), 4);
        assert_eq!(st[0].n, 11);
        assert_eq!(st[0].buckets.iter().sum::<usize>(), 11);
    }

    #[test]
    fn compare_two() {
        let s = st();
        let cmp = compare(&s, &s.sheets[0], &[0, 1]).unwrap();
        assert_eq!(cmp.cols.len(), 2);
        assert_eq!(cmp.labels.first().unwrap(), "Sexe");
        assert!(cmp.resume.starts_with("Meilleure moyenne"));
    }

    #[test]
    fn suggest_by_word_start() {
        let s = st();
        let v = suggest(&s.sheets[0], "fan");
        assert!(v.contains(&0) && v.contains(&8));
        assert!(suggest(&s.sheets[0], "").is_empty());
    }

    #[test]
    fn sorting() {
        let s = st();
        let mut sh = s.sheets[0].clone();
        sort_by_rank(&s, &mut sh);
        assert_eq!(sh.students[0].nom, "DOUMBIA FANTA");
        sort_alpha(&mut sh);
        assert_eq!(sh.students[0].nom, "COULIBALY ABOU");
    }
}
