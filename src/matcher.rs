//! Picks the app a spoken or typed name refers to.

use std::collections::BTreeMap;

use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::index::AppEntry;

/// The best app must score at least this many times the runner-up.
const LEAD_RATIO: f32 = 1.5;
/// The best app must reach this share of the score of a perfect match.
const MIN_QUALITY: f32 = 0.7;
const MAX_CANDIDATES: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    Confident(String),
    /// Candidate ids, best first. Callers must not act on these.
    Ambiguous(Vec<String>),
    None,
}

/// Lowercase without spaces or punctuation, so "fire fox" equals "Firefox".
fn normalize(text: &str) -> String {
    squash(text).to_lowercase()
}

/// Keeps case, which the fuzzy matcher uses to find word starts.
fn squash(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

pub fn best(query: &str, apps: &[AppEntry], aliases: &BTreeMap<String, String>) -> Match {
    let query = normalize(query);
    if query.is_empty() {
        return Match::None;
    }

    // Aliases are the user's own choice, so they outrank app names.
    let aliased: Vec<&str> = aliases
        .iter()
        .filter(|(alias, _)| normalize(alias) == query)
        .filter_map(|(_, id)| apps.iter().find(|app| app.id == *id))
        .map(|app| app.id.as_str())
        .collect();
    if let Some(result) = exact(aliased) {
        return result;
    }
    let named = apps
        .iter()
        .filter(|app| normalize(&app.name) == query)
        .map(|app| app.id.as_str())
        .collect();
    if let Some(result) = exact(named) {
        return result;
    }

    fuzzy(&query, apps, aliases)
}

fn exact(mut ids: Vec<&str>) -> Option<Match> {
    ids.sort_unstable();
    ids.dedup();
    match ids.as_slice() {
        [] => None,
        [id] => Some(Match::Confident((*id).to_owned())),
        _ => Some(Match::Ambiguous(
            ids.iter()
                .take(MAX_CANDIDATES)
                .map(|id| (*id).to_owned())
                .collect(),
        )),
    }
}

fn fuzzy(query: &str, apps: &[AppEntry], aliases: &BTreeMap<String, String>) -> Match {
    let mut matcher = Matcher::new(Config::DEFAULT);
    let atom = Atom::new(
        query,
        CaseMatching::Ignore,
        Normalization::Smart,
        AtomKind::Fuzzy,
        false,
    );
    let mut buffer = Vec::new();
    let mut score =
        |text: &str| atom.score(Utf32Str::new(&squash(text), &mut buffer), &mut matcher);
    let Some(perfect) = score(query) else {
        return Match::None;
    };

    let mut scored: Vec<(u16, &str)> = apps
        .iter()
        .filter_map(|app| {
            let own_aliases = aliases
                .iter()
                .filter(|(_, id)| **id == app.id)
                .map(|(alias, _)| alias);
            std::iter::once(&app.name)
                .chain(&app.generic_name)
                .chain(&app.keywords)
                .chain(own_aliases)
                .filter_map(|field| score(field))
                .max()
                .map(|best| (best, app.id.as_str()))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));

    let Some(&(top, id)) = scored.first() else {
        return Match::None;
    };
    let strong = f32::from(top) >= MIN_QUALITY * f32::from(perfect);
    let leads = scored
        .get(1)
        .is_none_or(|&(second, _)| f32::from(top) >= LEAD_RATIO * f32::from(second));
    if strong && leads {
        Match::Confident(id.to_owned())
    } else {
        Match::Ambiguous(
            scored
                .iter()
                .take(MAX_CANDIDATES)
                .map(|(_, id)| (*id).to_owned())
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, generic_name: Option<&str>) -> AppEntry {
        AppEntry {
            id: id.into(),
            name: name.into(),
            generic_name: generic_name.map(Into::into),
            keywords: Vec::new(),
            path: format!("{id}.desktop").into(),
        }
    }

    fn apps() -> Vec<AppEntry> {
        vec![
            app("org.mozilla.firefox", "Firefox", Some("Web Browser")),
            app("org.kde.konqueror", "Konqueror", Some("Web Browser")),
            app("firewall-config", "Firewall", None),
            app("org.kde.kcalc", "KCalc", Some("Calculator")),
        ]
    }

    fn find(query: &str) -> Match {
        best(query, &apps(), &BTreeMap::new())
    }

    fn confident(id: &str) -> Match {
        Match::Confident(id.into())
    }

    #[test]
    fn tolerates_spaces_and_missing_letters() {
        assert_eq!(find("fire fox"), confident("org.mozilla.firefox"));
        assert_eq!(find("Firefx"), confident("org.mozilla.firefox"));
        assert_eq!(find("calculator"), confident("org.kde.kcalc"));
    }

    #[test]
    fn close_scores_are_ambiguous() {
        let Match::Ambiguous(ids) = find("fire") else {
            panic!("expected ambiguous");
        };
        assert!(ids.contains(&"firewall-config".to_owned()));
        assert!(ids.contains(&"org.mozilla.firefox".to_owned()));
        assert!(matches!(find("web browser"), Match::Ambiguous(_)));
    }

    #[test]
    fn a_lone_weak_match_is_not_confident() {
        let apps = [app("x", "Kontact Mail Organizer Suite", None)];
        let result = best("kmos", &apps, &BTreeMap::new());
        assert!(!matches!(result, Match::Confident(_)), "{result:?}");
    }

    #[test]
    fn nothing_matches() {
        assert_eq!(find("zzzz"), Match::None);
        assert_eq!(find("  "), Match::None);
    }

    #[test]
    fn aliases_win() {
        let aliases = BTreeMap::from([("browser".to_owned(), "org.kde.konqueror".to_owned())]);
        assert_eq!(
            best("Browser", &apps(), &aliases),
            confident("org.kde.konqueror")
        );
    }

    #[test]
    fn alias_to_unknown_id_is_ignored() {
        let aliases = BTreeMap::from([("editor".to_owned(), "not.installed".to_owned())]);
        assert_eq!(best("editor", &apps(), &aliases), Match::None);
    }
}
