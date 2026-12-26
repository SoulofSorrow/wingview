//! The own deck pages of WingPad, and the names of the actions on their buttons.
//!
//! WingView only edits which buttons a page holds. It never triggers an action.

use std::{collections::HashSet, sync::LazyLock};

use crate::settings::{from_hex, to_hex};

/// Longest name of a page.
pub const LONGEST_NAME: usize = 24;

/// A page of the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Never changes.
    pub id: String,
    /// Empty for the page that every player starts with.
    pub name: String,
    /// Technical names of the actions, in order.
    pub actions: Vec<String>,
}

impl Page {
    /// The name on the screen, the same as in WingPad.
    pub fn title(&self) -> &str {
        if self.name.is_empty() { "Eigene" } else { &self.name }
    }
}

/// What the player typed as a name, without anything a name may not hold. May be empty.
pub fn clean_name(typed: &str) -> String {
    let plain: String = typed.chars().filter(|char| !char.is_control()).collect();
    plain.trim().chars().take(LONGEST_NAME).collect::<String>().trim_end().to_owned()
}

/// The form for the connection, described in `docs/shared-layout.md`.
pub fn encode(pages: &[Page]) -> String {
    if pages.is_empty() {
        return "-".to_owned();
    }
    let page = |page: &Page| format!("{}:{}:{}", page.id, to_hex(page.name.as_bytes()), page.actions.join(","));
    pages.iter().map(page).collect::<Vec<_>>().join(";")
}

/// Reads the output of [`encode`], or returns nothing when any part breaks the rules.
pub fn decode(text: &str) -> Option<Vec<Page>> {
    if text == "-" {
        return Some(Vec::new());
    }
    let mut ids = HashSet::new();
    let pages = text.split(';').map(|page| {
        let mut parts = page.split(':');
        let (id, name, actions) = (parts.next()?, parts.next()?, parts.next()?);
        let valid = parts.next().is_none()
            && (1..=16).contains(&id.len())
            && id.bytes().all(|byte| byte.is_ascii_digit() || byte.is_ascii_lowercase())
            && ids.insert(id);
        let name = String::from_utf8(from_hex(name)?).ok()?;
        let actions: Vec<&str> = if actions.is_empty() { Vec::new() } else { actions.split(',').collect() };
        let known =
            |action: &&str| (1..=64).contains(&action.len()) && action.bytes().all(|byte| byte.is_ascii_graphic());
        let mut seen = HashSet::new();
        let valid =
            valid && clean_name(&name) == name && actions.iter().all(|action| known(action) && seen.insert(*action));
        valid.then(|| Page { id: id.to_owned(), name, actions: actions.into_iter().map(str::to_owned).collect() })
    });
    // Also refuses digits that are not lowercase.
    pages.collect::<Option<Vec<_>>>().filter(|pages| encode(pages) == text)
}

/// An action that a button can have.
#[derive(Debug)]
pub struct Action {
    /// The technical name.
    pub name: &'static str,
    /// The name of its group on the screen.
    pub group: &'static str,
    /// The name on the screen.
    pub label: &'static str,
}

/// All known actions, in groups. `assets/actions.tsv` is a copy of the file in WingPad.
pub static ACTIONS: LazyLock<Vec<Action>> = LazyLock::new(|| {
    let lines = include_str!("../assets/actions.tsv").lines().filter(|line| !line.starts_with('#'));
    lines
        .filter_map(|line| {
            let mut cells = line.split('\t');
            let (name, group, _english, label) = (cells.next()?, cells.next()?, cells.next()?, cells.next()?);
            Some(Action { name, group: group_label(group), label })
        })
        .collect()
});

/// The name of an action on the screen. WingPad may know actions that are missing here.
pub fn label(action: &str) -> String {
    match ACTIONS.iter().find(|known| known.name == action) {
        Some(known) => known.label.to_owned(),
        None => action.strip_prefix("v_").unwrap_or(action).replace('_', " "),
    }
}

fn group_label(group: &str) -> &'static str {
    match group {
        "ship" => "Schiff",
        "doors" => "Türen",
        "modes" => "Modi",
        "flight" => "Flug",
        "ifcs" => "Flugassistenz",
        "power" => "Energie",
        "weapons" => "Waffen",
        "mining" => "Bergbau",
        "salvage" => "Bergung",
        "scan" => "Scan",
        "player" => "Figur",
        "comms" => "Funk und Headtracking",
        "emotes" => "Emotes",
        _ => "Sonstige",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str, name: &str, actions: &[&str]) -> Page {
        let actions = actions.iter().map(|action| (*action).to_owned()).collect();
        Page { id: id.to_owned(), name: name.to_owned(), actions }
    }

    #[test]
    fn pages_survive_the_way() {
        let pages = [page("own", "", &[]), page("a1", "Müll 🚀", &["v_lights", "mobiglas"])];
        assert_eq!(decode(&encode(&pages)).as_deref(), Some(&pages[..]));
        assert_eq!(encode(&[]), "-");
        assert_eq!(decode("-"), Some(Vec::new()));
    }

    #[test]
    fn pages_that_break_the_rules_are_refused() {
        let (name, action) = ("61".repeat(25), "x".repeat(65));
        let long = [format!("a:{name}:"), format!("a::{action}")];
        let short = [
            "", "a", "a:", "A::", "::", "a::;", "a::;a::", "a:6:", "a:C3BC:", "a:+f:", "a:ff:", "a:2061:", "a:0a:",
            "a::x,x", "a::x,", "a::x y", "a::x:",
        ];
        for text in short.into_iter().chain(long.iter().map(String::as_str)) {
            assert_eq!(decode(text), None, "{text}");
        }
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  a\n b "), "a b");
        assert_eq!(clean_name(&"🚀".repeat(30)), "🚀".repeat(24));
    }

    #[test]
    fn every_action_has_a_name_and_a_group() {
        assert_eq!(ACTIONS.len(), 193);
        assert!(ACTIONS.iter().all(|action| !action.label.is_empty() && action.group != "Sonstige"));
        assert_eq!(label("v_toggle_landing_system"), "Fahrwerk");
        assert_eq!(label("v_new_thing"), "new thing");
    }
}
