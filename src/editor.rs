//! The window in which the player edits the own deck pages of WingPad.

use eframe::egui::{
    self, Align, Align2, Button, CursorIcon, FontId, Id, Layout, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextEdit, vec2,
};

use crate::{
    hud::color,
    pages::{self, ACTIONS, LONGEST_NAME, Page},
    settings::to_hex,
    tablet::Tablet,
};

const TILE: egui::Vec2 = vec2(148.0, 62.0);

/// What the player is doing in the window.
#[derive(Default)]
pub struct Editor {
    /// Id of the open page.
    open: String,
    /// The name being typed, and the id of its page.
    name: Option<(String, String)>,
    /// The button whose place is being changed.
    marked: Option<String>,
    search: String,
    /// Whether the player has pressed "Seite löschen" once.
    deleting: bool,
    /// Moves the cursor into the name of a new page.
    focus_name: bool,
}

impl Editor {
    /// Draws the page list, the open page and the actions. Nothing is stored here: each change goes
    /// to the tablet at once.
    pub fn show(&mut self, ui: &mut egui::Ui, tablet: &Tablet) {
        let Some(shelf) = tablet.pages() else {
            let (text, tone) = if tablet.is_outdated() {
                ("WingPad auf dem Tablet ist zu alt dafür. Installiere dort die neue Version.", color::CAUTION)
            } else if tablet.is_there() {
                ("Die Seiten werden vom Tablet gelesen.", color::DIM)
            } else {
                ("Kein Tablet verbunden. Öffne WingPad auf dem Tablet und verbinde es mit dem Spiel.", color::DIM)
            };
            ui.label(RichText::new(text).color(tone));
            return;
        };
        let (text, tone) = if shelf.busy {
            ("Du bearbeitest gerade auf dem Tablet. Tippe dort auf „Fertig“, dann geht es hier weiter.", color::CAUTION)
        } else if shelf.refused {
            ("Auf dem Tablet hatte sich etwas geändert. Deine letzte Änderung wurde nicht übernommen.", color::CAUTION)
        } else {
            ("Jede Änderung ist sofort auf dem Tablet.", color::DATA)
        };
        ui.label(RichText::new(text).color(tone));
        let mut edited = shelf.pages.clone();
        let height = (ui.ctx().content_rect().height() - 287.0).clamp(150.0, 483.0);
        ui.add_enabled_ui(!shelf.busy, |ui| {
            let room = vec2(ui.available_width(), height);
            ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Min), |ui| {
                ui.allocate_ui(vec2(190.0, height), |ui| ui.vertical(|ui| self.page_list(ui, &mut edited)));
                ui.separator();
                ui.allocate_ui(vec2(4.0 * (TILE.x + 8.0) + 10.0, height), |ui| {
                    ui.vertical(|ui| self.page(ui, &mut edited));
                });
                ui.separator();
                ui.allocate_ui(vec2(270.0, height), |ui| ui.vertical(|ui| self.actions(ui, &mut edited)));
            });
        });
        tablet.change_pages(shelf.pages, edited);
    }

    fn page_list(&mut self, ui: &mut egui::Ui, pages: &mut Vec<Page>) {
        ui.set_width(190.0);
        if !pages.iter().any(|page| page.id == self.open) {
            self.turn_to(pages.first().map(|page| page.id.clone()).unwrap_or_default());
        }
        if ui.button("+ Neue Seite").clicked() {
            let mut random = [0; 4];
            // Without random numbers the system is broken; then nothing happens.
            if getrandom::fill(&mut random).is_ok() {
                let page = Page { id: to_hex(&random), name: "Neue Seite".to_owned(), actions: Vec::new() };
                self.turn_to(page.id.clone());
                self.focus_name = true;
                pages.push(page);
            }
        }
        ScrollArea::vertical().id_salt("pages").auto_shrink([false, false]).show(ui, |ui| {
            ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                for page in pages.iter() {
                    if ui.selectable_label(page.id == self.open, page.title()).clicked() {
                        self.turn_to(page.id.clone());
                    }
                }
            });
        });
    }

    fn turn_to(&mut self, id: String) {
        self.open = id;
        self.marked = None;
        self.deleting = false;
    }

    fn page(&mut self, ui: &mut egui::Ui, pages: &mut Vec<Page>) {
        ui.set_width(4.0 * (TILE.x + 8.0) + 10.0);
        let Some(at) = pages.iter().position(|page| page.id == self.open) else {
            ui.label("Du hast noch keine eigene Seite. Lege links eine an.");
            return;
        };
        let mut delete = false;
        ui.horizontal(|ui| {
            ui.set_min_height(38.0);
            let label = ui.label(RichText::new("Name").color(color::DIM));
            self.name_field(ui, pages, at, label.id);
            let text = if self.deleting { "Wirklich löschen?" } else { "Seite löschen" };
            let text = RichText::new(text).color(if self.deleting { color::DANGER } else { color::TEXT });
            if ui.button(text).clicked() {
                delete = self.deleting;
                self.deleting = true;
            }
        });
        if delete {
            pages.remove(at);
            self.turn_to(String::new());
            return;
        }
        let actions = &mut pages[at].actions;
        if self.marked.as_ref().is_some_and(|marked| !actions.contains(marked)) {
            self.marked = None;
        }
        let hint = if actions.is_empty() {
            "Diese Seite hat noch keine Tasten. Klicke rechts auf eine Aktion."
        } else {
            "Ziehe eine Taste an ihren Platz. Ein Klick wählt sie aus."
        };
        ui.label(RichText::new(hint).size(14.0).color(color::DIM));
        ui.add_enabled_ui(self.marked.is_some(), |ui| {
            ui.horizontal(|ui| {
                let place = actions.iter().position(|action| Some(action) == self.marked.as_ref());
                let (before, after) = (ui.button("Nach vorn").clicked(), ui.button("Nach hinten").clicked());
                let remove = ui.button("Entfernen").clicked();
                let Some(place) = place else { return };
                if before && place > 0 {
                    actions.swap(place, place - 1);
                } else if after && place + 1 < actions.len() {
                    actions.swap(place, place + 1);
                } else if remove {
                    actions.remove(place);
                }
            });
        });
        ScrollArea::vertical()
            .id_salt("buttons")
            .auto_shrink([false, false])
            .show(ui, |ui| ui.horizontal_wrapped(|ui| self.tiles(ui, actions)));
    }

    fn name_field(&mut self, ui: &mut egui::Ui, pages: &mut [Page], at: usize, label: Id) {
        // Turning the page ends the typing on the old one.
        if self.name.as_ref().is_some_and(|(id, _)| *id != pages[at].id) {
            self.keep_name(pages);
        }
        let page = &pages[at];
        let (_, typed) = self.name.get_or_insert_with(|| (page.id.clone(), page.title().to_owned()));
        let field = TextEdit::singleline(typed).char_limit(LONGEST_NAME).desired_width(260.0);
        let field = ui.add(field).labelled_by(label);
        if std::mem::take(&mut self.focus_name) {
            field.request_focus();
            let all =
                egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(LONGEST_NAME));
            let mut state = TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), field.id);
        } else if !field.has_focus() {
            // Also shows a name that was changed on the tablet.
            self.keep_name(pages);
        }
    }

    /// Takes over the typed name, unless it is empty or still the old one.
    fn keep_name(&mut self, pages: &mut [Page]) {
        let Some((id, typed)) = self.name.take() else { return };
        let name = pages::clean_name(&typed);
        if let Some(page) = pages.iter_mut().find(|page| page.id == id)
            && !name.is_empty()
            && name != page.title()
        {
            page.name = name;
        }
    }

    fn tiles(&mut self, ui: &mut egui::Ui, actions: &mut Vec<String>) {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let mut moved = None;
        for (place, action) in actions.iter().enumerate() {
            let label = pages::label(action);
            let marked = self.marked.as_ref() == Some(action);
            let button = Button::new(RichText::new(&label).size(15.0)).wrap().selected(marked).min_size(TILE);
            let tile = ui.add_sized(TILE, button.sense(Sense::click_and_drag()));
            if tile.clicked() {
                self.marked = (!marked).then(|| action.clone());
            }
            tile.dnd_set_drag_payload(place);
            if tile.dnd_hover_payload::<usize>().is_some_and(|from| *from != place) {
                ui.painter().rect_stroke(tile.rect, 4.0, Stroke::new(2.0, color::DATA), StrokeKind::Inside);
            }
            if let Some(from) = tile.dnd_release_payload::<usize>() {
                moved = Some((*from, place));
            }
            if tile.dragged()
                && let Some(finger) = ui.ctx().pointer_interact_pos()
            {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                let layer = egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragged"));
                let painter = ui.ctx().layer_painter(layer);
                let text = painter.layout_no_wrap(label, FontId::proportional(15.0), color::TEXT);
                let rect = egui::Rect::from_center_size(finger, text.size() + vec2(20.0, 14.0));
                painter.rect(rect, 4.0, color::LIT, Stroke::new(1.0, color::DATA), StrokeKind::Inside);
                painter.galley(rect.min + vec2(10.0, 7.0), text, color::TEXT);
            }
        }
        if let Some((from, to)) = moved
            && from < actions.len()
        {
            let action = actions.remove(from);
            actions.insert(to, action);
        }
    }

    fn actions(&mut self, ui: &mut egui::Ui, pages: &mut [Page]) {
        ui.set_width(270.0);
        let Some(page) = pages.iter_mut().find(|page| page.id == self.open) else { return };
        let label = ui.label(RichText::new("Aktion suchen").color(color::DIM));
        ui.add(TextEdit::singleline(&mut self.search).desired_width(f32::INFINITY)).labelled_by(label.id);
        let wanted = self.search.trim().to_lowercase();
        ScrollArea::vertical().id_salt("actions").auto_shrink([false, false]).show(ui, |ui| {
            let mut group = "";
            let mut added = None;
            for action in ACTIONS.iter() {
                let there = page.actions.iter().any(|other| other == action.name);
                if there || !action.label.to_lowercase().contains(&wanted) {
                    continue;
                }
                if group != action.group {
                    group = action.group;
                    ui.add_space(6.0);
                    ui.label(RichText::new(group).color(color::DATA));
                }
                if ui.add(Button::new(action.label).wrap().frame(false)).clicked() {
                    added = Some(action.name.to_owned());
                }
            }
            if group.is_empty() {
                ui.label(RichText::new("Keine weitere Aktion passt zu deiner Suche.").color(color::DIM));
            }
            page.actions.extend(added);
        });
    }
}

/// The window around the editor, `large` while it shows pages. Returns whether it stays open.
pub fn window(ctx: &egui::Context, large: bool, content: impl FnOnce(&mut egui::Ui)) -> bool {
    let mut keep = true;
    let window = egui::Window::new("Eigene Seiten bearbeiten")
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .collapsible(false)
        .resizable(false);
    let window = if large {
        // Small windows of the program scroll instead.
        let room = ctx.content_rect().size() - vec2(50.0, 110.0);
        window.fixed_size(room.min(vec2(1190.0, 660.0))).scroll([true, true])
    } else {
        window.default_width(560.0)
    };
    window.show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 7.0;
        content(ui);
        keep = !ui.button("Schließen").clicked();
    });
    keep
}
