//! Petits utilitaires de texte (équivalents de norm / f2 / rk du JavaScript).
use unicode_normalization::UnicodeNormalization;

/// Minuscules sans accents (comme `norm` du JS).
pub fn norm(s: &str) -> String {
    s.nfd()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .collect::<String>()
        .to_lowercase()
}

/// Nom normalisé pour comparer deux élèves (espaces multiples réduits).
pub fn norm_name(s: &str) -> String {
    norm(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Arrondi à 2 décimales, virgule française : 12,50
pub fn f2(n: f64) -> String {
    let r = (n * 100.0).round() / 100.0;
    format!("{:.2}", r).replace('.', ",")
}

/// Comme f2 mais sans « ,00 » final : 38 au lieu de 38,00
pub fn f2_trim(n: f64) -> String {
    f2(n).replace(",00", "")
}

/// Pourcentage a/b en %, « – » si b = 0.
pub fn pct(a: f64, b: f64) -> String {
    if b == 0.0 {
        "–".into()
    } else {
        f2(a * 100.0 / b)
    }
}

/// 1 → « 1er », 2 → « 2ième ».
pub fn rk(k: usize) -> String {
    if k == 1 {
        "1er".into()
    } else {
        format!("{k}ième")
    }
}

/// Nombre sans décimales inutiles, virgule française (pour les notes).
pub fn num_fr(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    if (r - r.round()).abs() < 1e-9 {
        format!("{}", r as i64)
    } else {
        format!("{}", r).replace('.', ",")
    }
}

/// Lit un nombre saisi (virgule ou point).
pub fn parse_num(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Supprime les chevrons et tronque (équivalent de escText + slice).
pub fn clean_text(s: &str, max: usize) -> String {
    s.chars().filter(|c| *c != '<' && *c != '>').take(max).collect()
}

/// Nom de fichier sûr (ASCII, tirets).
pub fn safe_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.nfd().filter(|c| !('\u{0300}'..='\u{036f}').contains(c)) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(40).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        assert_eq!(norm("ÉLÈVE Zoé"), "eleve zoe");
        assert_eq!(f2(12.5), "12,50");
        assert_eq!(f2_trim(38.0), "38");
        assert_eq!(rk(1), "1er");
        assert_eq!(rk(12), "12ième");
        assert_eq!(pct(1.0, 0.0), "–");
        assert_eq!(num_fr(12.5), "12,5");
        assert_eq!(parse_num("12,5"), Some(12.5));
        assert_eq!(safe_name("CM1 – Ouest/é"), "CM1-Ouest-e");
    }
}
