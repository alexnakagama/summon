//! Whisper's initial prompt: the names it is likely to hear.

use std::collections::{BTreeMap, HashSet};

use crate::index::AppEntry;

/// App names and alias keys, each ended by a full stop: with commas, whisper
/// glues the verb to the name ("OpenKCal", ADR 0011). Whisper drops the front of a long
/// prompt, so the most useful names go last: multi-word app names, then
/// single-word ones, then aliases.
pub fn vocabulary(apps: &[AppEntry], aliases: &BTreeMap<String, String>) -> String {
    let (multi, single): (Vec<String>, Vec<String>) = apps
        .iter()
        .map(|app| clean(&app.name))
        .partition(|name| name.contains(char::is_whitespace));
    let names: Vec<String> = multi
        .into_iter()
        .chain(single)
        .chain(aliases.keys().map(|alias| clean(alias)))
        .filter(|name| !name.is_empty())
        .collect();

    // Walked backwards so that the last of two equal names is the one kept.
    let mut seen = HashSet::new();
    let mut kept: Vec<&str> = names
        .iter()
        .rev()
        .filter(|name| seen.insert(name.to_lowercase()))
        .map(String::as_str)
        .collect();
    kept.reverse();
    if kept.is_empty() {
        return String::new();
    }
    format!(" {}.", kept.join(". "))
}

fn clean(name: &str) -> String {
    let printable: String = name.chars().filter(|c| !c.is_control()).collect();
    printable.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(names: &[&str]) -> Vec<AppEntry> {
        names
            .iter()
            .map(|name| AppEntry {
                id: (*name).into(),
                name: (*name).into(),
                generic_name: None,
                keywords: Vec::new(),
                path: format!("{name}.desktop").into(),
            })
            .collect()
    }

    fn aliases(keys: &[&str]) -> BTreeMap<String, String> {
        keys.iter()
            .map(|key| ((*key).into(), "id".into()))
            .collect()
    }

    #[test]
    fn orders_multi_word_then_single_word_then_aliases() {
        let apps = apps(&[
            "Firefox",
            "System Settings",
            "Dolphin",
            "LibreOffice Writer",
        ]);
        assert_eq!(
            vocabulary(&apps, &aliases(&["web browser", "files"])),
            " System Settings. LibreOffice Writer. Firefox. Dolphin. files. web browser."
        );
    }

    #[test]
    fn keeps_the_last_of_names_differing_only_in_case() {
        let apps = apps(&["Dolphin", "Konsole", "DOLPHIN"]);
        assert_eq!(
            vocabulary(&apps, &aliases(&["konsole"])),
            " DOLPHIN. konsole."
        );
    }

    #[test]
    fn removes_control_characters_and_skips_blank_names() {
        let apps = apps(&["Dol\0phin", " ", "\0", "Kate\n"]);
        assert_eq!(vocabulary(&apps, &aliases(&["\t"])), " Dolphin. Kate.");
    }

    #[test]
    fn nothing_to_name_gives_an_empty_prompt() {
        assert_eq!(vocabulary(&[], &BTreeMap::new()), "");
    }
}
