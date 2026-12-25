//! Which panels the PC shows, and how they fill the window.

use eframe::egui::{Rect, pos2, vec2};

/// Space between two panels.
const GAP: f32 = 14.0;
/// Larger than this, a few panels would only look coarse.
const MOST_ZOOM: f32 = 1.8;
/// A panel becomes at most this much higher than designed; the rest stays free.
const MOST_STRETCH: f32 = 1.5;

/// A part of the overview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it")]
pub enum Panel {
    Flight,
    Assists,
    Ship,
    Warnings,
    Power,
    Quantum,
    Weapons,
    Contract,
    Vitals,
    Location,
    Account,
    Tech,
}

impl Panel {
    /// The panels aboard a ship, in the order in which they fill the columns.
    pub const ABOARD: [Self; 11] = [
        Self::Flight,
        Self::Assists,
        Self::Ship,
        Self::Warnings,
        Self::Power,
        Self::Quantum,
        Self::Weapons,
        Self::Contract,
        Self::Vitals,
        Self::Location,
        Self::Account,
    ];
    /// The panels without a ship.
    pub const ON_FOOT: [Self; 4] = [Self::Vitals, Self::Location, Self::Account, Self::Contract];
    /// The panels that WingPad has too, so that they can move to the tablet.
    pub const SHARED: [Self; 11] = [
        Self::Flight,
        Self::Ship,
        Self::Warnings,
        Self::Power,
        Self::Quantum,
        Self::Weapons,
        Self::Contract,
        Self::Vitals,
        Self::Location,
        Self::Account,
        Self::Tech,
    ];

    /// The name on the screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::Flight => "Flug",
            Self::Assists => "Flugassistenz",
            Self::Ship => "Schiff",
            Self::Warnings => "Warnungen",
            Self::Power => "Energie",
            Self::Quantum => "Quantum-Antrieb",
            Self::Weapons => "Waffen",
            Self::Contract => "Auftrag",
            Self::Vitals => "Spieler",
            Self::Location => "Ort",
            Self::Account => "Konto und CrimeStat",
            Self::Tech => "Bildrate, Ping und Server",
        }
    }

    /// The names of the same panels in WingPad. Settings and the shared layout use them.
    pub fn names(self) -> &'static str {
        match self {
            Self::Flight => "FLIGHT",
            Self::Assists => "",
            Self::Ship => "SHIP",
            Self::Warnings => "LAMPS",
            Self::Power => "POWER",
            Self::Quantum => "QUANTUM",
            Self::Weapons => "WEAPONS",
            Self::Contract => "CONTRACT",
            Self::Vitals => "VITALS",
            Self::Location => "LOCATION",
            Self::Account => "PILOT",
            Self::Tech => "COMPUTER,CONNECTION,SERVER",
        }
    }

    /// Share of the window width and of the height of a column in the full overview.
    fn design(self) -> (f32, f32) {
        match self {
            Self::Flight => (0.245, 0.655),
            Self::Assists => (0.245, 0.345),
            Self::Ship => (0.27, 0.54),
            Self::Warnings => (0.27, 0.22),
            Self::Power => (0.27, 0.24),
            Self::Quantum => (0.24, 0.265),
            Self::Weapons => (0.24, 0.475),
            Self::Contract => (0.24, 0.26),
            Self::Vitals => (0.245, 0.59),
            Self::Location => (0.245, 0.265),
            Self::Account => (0.245, 0.145),
            // Has its own line below the panels.
            Self::Tech => (0.0, 0.0),
        }
    }
}

/// Joins the names of the panels with commas.
pub fn join(panels: impl IntoIterator<Item = Panel>) -> String {
    panels.into_iter().map(Panel::names).filter(|names| !names.is_empty()).collect::<Vec<_>>().join(",")
}

/// Reads the output of [`join`]. Unknown names are left out.
pub fn split(names: &str) -> Vec<Panel> {
    let names: Vec<&str> = names.split(',').collect();
    Panel::SHARED
        .into_iter()
        .filter(|panel| panel.names().split(',').next().is_some_and(|first| names.contains(&first)))
        .collect()
}

/// Finds a place for each panel: fewer panels are shown larger. Returns the zoom and the places in
/// zoomed units.
pub fn arrange(panels: &[Panel], area: Rect, lying: bool) -> (f32, Vec<(Panel, Rect)>) {
    // Columns of the full overview, and how many full heights fit into one of them.
    let (most, capacity) = if lying { (4, 1.0) } else { (2, 2.0) };
    let heights: Vec<f32> = panels.iter().map(|panel| panel.design().1).collect();
    let mut best: Option<(f32, Vec<usize>)> = None;
    for count in 1..=most.min(panels.len()) {
        let (load, sizes) = columns(&heights, count);
        let zoom = (most as f32 / count as f32).min(capacity / load).min(MOST_ZOOM);
        // At the same zoom more columns use the window better.
        if best.as_ref().is_none_or(|(best, _)| zoom > best - 1e-3) {
            best = Some((zoom, sizes));
        }
    }
    let Some((zoom, sizes)) = best else { return (1.0, Vec::new()) };

    let area = area / zoom;
    let mut rest = panels;
    let groups: Vec<&[Panel]> = sizes
        .iter()
        .map(|size| {
            let (group, after) = rest.split_at(*size);
            rest = after;
            group
        })
        .collect();
    let width = |group: &[Panel]| group.iter().map(|panel| panel.design().0).fold(0.0, f32::max);
    let widths: f32 = groups.iter().map(|group| width(group)).sum();
    let wide = area.width() - GAP * (groups.len() - 1) as f32;
    let mut left = area.left();
    let mut places = Vec::with_capacity(panels.len());
    for group in groups {
        let load: f32 = group.iter().map(|panel| panel.design().1).sum();
        let stretch = capacity / (zoom * load);
        let high = (area.height() - GAP * (group.len() - 1) as f32) * (MOST_STRETCH / stretch).min(1.0);
        let size = wide * width(group) / widths;
        let mut top = area.top();
        for panel in group {
            let place = Rect::from_min_size(pos2(left, top), vec2(size, high * panel.design().1 / load));
            top = place.bottom() + GAP;
            places.push((*panel, place));
        }
        left += size + GAP;
    }
    (zoom, places)
}

/// Splits the heights into `count` columns, in order and as evenly as possible. Returns the
/// height of the highest column and the number of panels in each.
fn columns(heights: &[f32], count: usize) -> (f32, Vec<usize>) {
    if count == 1 {
        return (heights.iter().sum(), vec![heights.len()]);
    }
    (1..=heights.len() + 1 - count)
        .map(|size| {
            let (load, mut sizes) = columns(&heights[size..], count - 1);
            sizes.insert(0, size);
            (load.max(heights[..size].iter().sum()), sizes)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LYING: Rect = Rect { min: pos2(20.0, 84.0), max: pos2(1900.0, 1036.0) };
    const UPRIGHT: Rect = Rect { min: pos2(20.0, 84.0), max: pos2(1060.0, 1876.0) };

    #[test]
    fn the_full_overview_has_its_four_columns() {
        let (zoom, places) = arrange(&Panel::ABOARD, LYING, true);
        assert!((zoom - 1.0).abs() < 0.01, "{zoom}");
        let first_row: Vec<Panel> =
            places.iter().filter(|(_, place)| place.top() == LYING.top()).map(|(panel, _)| *panel).collect();
        assert_eq!(first_row, [Panel::Flight, Panel::Ship, Panel::Quantum, Panel::Vitals]);
    }

    #[test]
    fn every_selection_fits_without_overlap() {
        for (area, lying) in [(LYING, true), (UPRIGHT, false)] {
            for mask in 1_u32..1 << Panel::ABOARD.len() {
                let chosen: Vec<Panel> =
                    (0..Panel::ABOARD.len()).filter(|bit| mask >> bit & 1 == 1).map(|bit| Panel::ABOARD[bit]).collect();
                let (zoom, places) = arrange(&chosen, area, lying);
                assert!(zoom > 0.99, "{chosen:?}: {zoom}");
                assert_eq!(places.iter().map(|(panel, _)| *panel).collect::<Vec<_>>(), chosen);
                let free = (area / zoom).expand(0.1);
                for (index, (panel, place)) in places.iter().enumerate() {
                    assert!(free.contains_rect(*place), "{chosen:?}: {panel:?} {place:?}");
                    assert!(places[..index].iter().all(|(_, other)| !other.intersects(*place)), "{chosen:?}");
                }
            }
        }
    }

    #[test]
    fn fewer_panels_are_shown_larger() {
        let zoom = |panels: &[Panel]| arrange(panels, LYING, true).0;
        assert!(zoom(&Panel::ON_FOOT) > 1.3);
        assert!(zoom(&[Panel::Flight, Panel::Ship]) > zoom(&Panel::ABOARD[..5]));
        assert!(zoom(&[Panel::Account]) <= MOST_ZOOM);
    }

    #[test]
    fn nothing_needs_no_place() {
        assert!(arrange(&[], LYING, true).1.is_empty());
    }

    #[test]
    fn names_survive_and_unknown_ones_are_left_out() {
        assert_eq!(split(&join(Panel::SHARED)), Panel::SHARED);
        assert_eq!(split("NEW,LAMPS,,PILOT"), [Panel::Warnings, Panel::Account]);
        assert_eq!(split(""), []);
        assert_eq!(join([Panel::Assists, Panel::Tech]), "COMPUTER,CONNECTION,SERVER");
    }
}
