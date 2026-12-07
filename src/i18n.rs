//! Langue de l'installation : `PRINTR_LANG=en` passe l'interface, les messages et les tickets en
//! anglais, `PRINTR_LANG=it` en italien ; le français reste la langue par défaut.
//!
//! Les traductions anglaises sont écrites à côté du texte français, là où il sert :
//! `t("Bonjour", "Hello")` pour une chaîne fixe, `tr!("{n} blocs", "{n} blocks")` pour une chaîne
//! formatée. L'italien est un catalogue (`i18n_it`) indexé par la phrase française : les
//! placeholders de `tr!` restent dans le même ordre.

use std::cell::Cell;
use std::sync::OnceLock;

use chrono::{Datelike, NaiveDate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Fr,
    En,
    It,
}

impl Lang {
    fn parse(value: &str) -> Option<Lang> {
        match value.trim().to_ascii_lowercase().get(..2)? {
            "fr" => Some(Lang::Fr),
            "en" => Some(Lang::En),
            "it" => Some(Lang::It),
            _ => None,
        }
    }

    /// Code BCP 47, pour `<html lang>` et les en-têtes HTTP.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
            Lang::It => "it",
        }
    }
}

static LANG: OnceLock<Lang> = OnceLock::new();

thread_local! {
    /// Langue imposée au fil courant (tests, rendu des exemples dans les deux langues).
    static FORCED: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// Langue en vigueur : `PRINTR_LANG` (« en », « en_US.UTF-8 »…), français sinon.
pub fn lang() -> Lang {
    FORCED.get().unwrap_or_else(|| *LANG.get_or_init(from_env))
}

#[cfg(not(test))]
fn from_env() -> Lang {
    std::env::var("PRINTR_LANG").ok().as_deref().and_then(Lang::parse).unwrap_or(Lang::Fr)
}

/// Les tests ne dépendent pas de l'environnement : français par défaut, `with_lang` pour l'anglais.
#[cfg(test)]
fn from_env() -> Lang {
    Lang::Fr
}

pub fn en() -> bool {
    lang() == Lang::En
}

pub fn it() -> bool {
    lang() == Lang::It
}

fn italian(fr: &str) -> Option<&'static str> {
    crate::i18n_it::map().get(fr).copied()
}

/// Remplace le français déjà formaté par l'italien, si le modèle italien a les mêmes trous.
pub fn rewrite_it(template_fr: &str, rendered_fr: &str) -> String {
    let Some(template_it) = italian(template_fr) else { return rendered_fr.to_owned() };
    let Some(values) = extract_holes(template_fr, rendered_fr) else { return rendered_fr.to_owned() };
    fill_holes(template_it, &values).unwrap_or_else(|| rendered_fr.to_owned())
}

enum Part<'a> {
    Text(&'a str),
    Hole,
}

fn parts(template: &str) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        if start > 0 {
            out.push(Part::Text(&rest[..start]));
        }
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else { break };
        out.push(Part::Hole);
        rest = &after[end + 1..];
    }
    if !rest.is_empty() {
        out.push(Part::Text(rest));
    }
    out
}

fn extract_holes(template: &str, rendered: &str) -> Option<Vec<String>> {
    let parts = parts(template);
    let mut rest = rendered;
    let mut values = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        match part {
            Part::Text(lit) => {
                rest = rest.strip_prefix(lit)?;
            }
            Part::Hole => {
                let next = parts[index + 1..].iter().find_map(|p| match p {
                    Part::Text(s) if !s.is_empty() => Some(*s),
                    _ => None,
                });
                if let Some(lit) = next {
                    let pos = rest.find(lit)?;
                    values.push(rest[..pos].to_owned());
                    rest = &rest[pos..];
                } else {
                    values.push(rest.to_owned());
                    rest = "";
                }
            }
        }
    }
    if rest.is_empty() { Some(values) } else { None }
}

fn fill_holes(template: &str, values: &[String]) -> Option<String> {
    let parts = parts(template);
    let holes = parts.iter().filter(|p| matches!(p, Part::Hole)).count();
    if holes != values.len() {
        return None;
    }
    let mut out = String::new();
    let mut i = 0;
    for part in parts {
        match part {
            Part::Text(s) => out.push_str(s),
            Part::Hole => {
                out.push_str(&values[i]);
                i += 1;
            }
        }
    }
    Some(out)
}

/// Exécute `f` dans la langue donnée, sur ce fil seulement.
pub fn with_lang<T>(lang: Lang, f: impl FnOnce() -> T) -> T {
    let before = FORCED.replace(Some(lang));
    let out = f();
    FORCED.set(before);
    out
}

/// La chaîne de la langue en vigueur.
pub fn t(fr: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::En => en,
        Lang::It => italian(fr).unwrap_or(fr),
        Lang::Fr => fr,
    }
}

/// `format!` dans la langue en vigueur : `tr!("{n} blocs", "{n} blocks")`.
#[macro_export]
macro_rules! tr {
    ($fr:literal, $en:literal $(,)?) => {{
        match $crate::i18n::lang() {
            $crate::i18n::Lang::En => format!($en),
            $crate::i18n::Lang::It => $crate::i18n::rewrite_it($fr, &format!($fr)),
            $crate::i18n::Lang::Fr => format!($fr),
        }
    }};
    ($fr:literal, $en:literal, $($arg:tt)+) => {{
        match $crate::i18n::lang() {
            $crate::i18n::Lang::En => format!($en, $($arg)+),
            $crate::i18n::Lang::It => $crate::i18n::rewrite_it($fr, &format!($fr, $($arg)+)),
            $crate::i18n::Lang::Fr => format!($fr, $($arg)+),
        }
    }};
}

#[rustfmt::skip]
const DAYS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
#[rustfmt::skip]
const MONTHS: [&str; 12] = [
    "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre",
    "novembre", "décembre",
];
#[rustfmt::skip]
const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
#[rustfmt::skip]
const MONTHS_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
    "November", "December",
];
#[rustfmt::skip]
const DAYS_IT: [&str; 7] = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"];
#[rustfmt::skip]
const DAYS_IT_SHORT: [&str; 7] = ["lun.", "mar.", "mer.", "gio.", "ven.", "sab.", "dom."];
#[rustfmt::skip]
const MONTHS_IT: [&str; 12] = [
    "gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre",
    "ottobre", "novembre", "dicembre",
];

/// « mercredi », « Wednesday ».
pub fn weekday(date: NaiveDate) -> &'static str {
    let i = date.weekday().num_days_from_monday() as usize;
    match lang() {
        Lang::En => DAYS_EN[i],
        Lang::It => DAYS_IT[i],
        Lang::Fr => DAYS[i],
    }
}

/// « mer. », « Wed », « mer. ».
pub fn weekday_short(date: NaiveDate) -> String {
    let i = date.weekday().num_days_from_monday() as usize;
    match lang() {
        Lang::En => DAYS_EN[i][..3].to_owned(),
        Lang::It => DAYS_IT_SHORT[i].to_owned(),
        Lang::Fr => format!("{}.", &DAYS[i][..3]),
    }
}

/// « octobre », « October », « ottobre ».
pub fn month(month0: u32) -> &'static str {
    match lang() {
        Lang::En => MONTHS_EN[month0 as usize],
        Lang::It => MONTHS_IT[month0 as usize],
        Lang::Fr => MONTHS[month0 as usize],
    }
}

pub fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// « 1er octobre », « 7 octobre » ; « October 1 », « October 7 ».
pub fn day_month(date: NaiveDate) -> String {
    let name = month(date.month0());
    match (lang(), date.day()) {
        (Lang::En, d) => format!("{name} {d}"),
        (Lang::Fr, 1) => format!("1er {name}"),
        (Lang::It, 1) => format!("1° {name}"),
        (_, d) => format!("{d} {name}"),
    }
}

/// « mardi 7 octobre 2026 », « Tuesday, October 7, 2026 », « martedì 7 ottobre 2026 ».
pub fn long_date(date: NaiveDate) -> String {
    if en() {
        format!("{}, {}, {}", weekday(date), day_month(date), date.year())
    } else {
        format!("{} {} {}", weekday(date), day_month(date), date.year())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let d = NaiveDate::from_ymd_opt(2026, 10, 7).unwrap();
        with_lang(Lang::Fr, || {
            assert_eq!(long_date(d), "mercredi 7 octobre 2026");
            assert_eq!(weekday_short(d), "mer.");
            let d = NaiveDate::from_ymd_opt(2026, 8, 1).unwrap();
            assert_eq!(capitalize(&long_date(d)), "Samedi 1er août 2026");
        });
        with_lang(Lang::En, || {
            assert_eq!(long_date(d), "Wednesday, October 7, 2026");
            assert_eq!(weekday_short(d), "Wed");
            assert_eq!(tr!("{} blocs", "{} blocks", 3), "3 blocks");
        });
    }

    #[test]
    fn parses_locales() {
        assert_eq!(Lang::parse("en_US.UTF-8"), Some(Lang::En));
        assert_eq!(Lang::parse("FR"), Some(Lang::Fr));
        assert_eq!(Lang::parse("it"), Some(Lang::It));
        assert_eq!(Lang::parse("italiano"), Some(Lang::It));
        assert_eq!(Lang::parse("de"), None);
    }

    #[test]
    fn italian_dates_and_holes() {
        let d = NaiveDate::from_ymd_opt(2026, 10, 7).unwrap();
        with_lang(Lang::It, || {
            assert_eq!(long_date(d), "mercoledì 7 ottobre 2026");
            assert_eq!(weekday_short(d), "mer.");
            let first = NaiveDate::from_ymd_opt(2026, 8, 1).unwrap();
            assert_eq!(day_month(first), "1° agosto");
            let moves = 2;
            let unit = "mosse";
            let rating = 1200;
            assert_eq!(
                tr!("en {moves} {unit} · niveau {rating}", "in {moves} {unit} · rating {rating}", rating = rating),
                "in 2 mosse · livello 1200"
            );
            assert_eq!(rewrite_it("{}, {a} ans", "Léo, 8 ans"), "Léo, 8 anni");
            assert_eq!(rewrite_it("J-{d}", "J-3"), "tra 3 g");
            assert_eq!(t("Mots mêlés", "Word search"), "Parole intrecciate");
            assert_eq!(t("Fête du jour : {}", "French name day: {}"), "Festa del giorno: {}");
        });
        let values = extract_holes("Lune : {} en {}", "Lune : gibbeuse en Lion").unwrap();
        assert_eq!(values, ["gibbeuse".to_owned(), "Lion".to_owned()]);
        assert_eq!(fill_holes("Luna: {} in {}", &values).unwrap(), "Luna: gibbeuse in Lion");
    }
}
