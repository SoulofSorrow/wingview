//! The look of a ship display, drawn from scratch: no artwork of the game is used.
//!
//! Everything is drawn in logical units. [`Hud`] scales them to the window, so the overview looks
//! the same on every screen and never needs a scroll bar.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Galley, Mesh, Painter, Pos2, Rect, Shape,
    Stroke, Vec2,
    epaint::text::VariationCoords,
    pos2,
    text::{LayoutJob, TextFormat},
    vec2,
};

use crate::format::ratio;

/// Colors of the display. Dark only: it stands next to a game screen, often in a dim room.
pub mod color {
    use eframe::egui::Color32;

    /// Behind everything.
    pub const BACKGROUND: Color32 = Color32::from_rgb(0x04, 0x09, 0x12);
    /// Light that falls in from above.
    pub const GLOW: Color32 = Color32::from_rgb(0x0E, 0x29, 0x47);
    /// Lower end of a panel.
    pub const PANEL: Color32 = Color32::from_rgb(0x08, 0x13, 0x22);
    /// Upper end of a panel.
    pub const RAISED: Color32 = Color32::from_rgb(0x10, 0x23, 0x3A);
    /// Hairlines and empty gauges.
    pub const LINE: Color32 = Color32::from_rgb(0x1D, 0x35, 0x52);
    /// Bright corners.
    pub const EDGE: Color32 = Color32::from_rgb(0x3B, 0x6A, 0x9A);
    /// Values.
    pub const TEXT: Color32 = Color32::from_rgb(0xEA, 0xF4, 0xFF);
    /// Labels.
    pub const DIM: Color32 = Color32::from_rgb(0x8F, 0xB3, 0xD9);
    /// Gauges and everything that is on.
    pub const DATA: Color32 = Color32::from_rgb(0x52, 0xB4, 0xFF);
    /// Fill of a lit field.
    pub const LIT: Color32 = Color32::from_rgb(0x0D, 0x31, 0x57);
    /// Something needs attention.
    pub const CAUTION: Color32 = Color32::from_rgb(0xF0, 0xAC, 0x3C);
    /// Something is wrong.
    pub const DANGER: Color32 = Color32::from_rgb(0xFF, 0x5A, 0x4D);
}

const FONT: &str = "saira";

/// Weight of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// Running text.
    Normal,
    /// Values and labels.
    Medium,
    /// Titles.
    Bold,
}

impl Weight {
    fn value(self) -> f32 {
        match self {
            Self::Normal => 400.0,
            Self::Medium => 500.0,
            Self::Bold => 650.0,
        }
    }
}

/// Makes Saira the font of the program. The built-in fonts stay as a fallback for other scripts.
pub fn install_font(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut saira = FontData::from_static(include_bytes!("../assets/saira.ttf"));
    // Without this the menus would use the thinnest cut, which is the default of the file.
    saira.tweak.coords = VariationCoords::new([(b"wght", Weight::Medium.value()), (b"wdth", 88.0)]);
    fonts.font_data.insert(FONT.to_owned(), Arc::new(saira));
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.entry(family).or_default().insert(0, FONT.to_owned());
    }
    ctx.set_fonts(fonts);
}

/// Sets the font and the look of windows, menus and input fields.
pub fn install_style(ctx: &egui::Context) {
    install_font(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals.override_text_color = Some(color::TEXT);
        style.visuals.window_fill = color::PANEL;
        style.visuals.panel_fill = color::BACKGROUND;
        style.visuals.window_stroke = egui::Stroke::new(1.0, color::EDGE);
        style.visuals.selection.bg_fill = color::LIT;
        style.visuals.text_edit_bg_color = Some(color::BACKGROUND);
        let widgets = &mut style.visuals.widgets;
        for (widget, fill, line) in [
            (&mut widgets.inactive, color::RAISED, color::LINE),
            (&mut widgets.hovered, color::LIT, color::DATA),
            (&mut widgets.active, color::LIT, color::DATA),
            (&mut widgets.open, color::PANEL, color::LINE),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = egui::Stroke::new(1.0, line);
        }
        style.spacing.window_margin = egui::Margin::same(16);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.interaction.selectable_labels = false;
        for font in style.text_styles.values_mut() {
            font.size = 17.0;
        }
    });
}

/// A gauge color that warns when little is left.
pub fn level_color(level: f32) -> Color32 {
    match ratio(level) {
        level if level < 0.15 => color::DANGER,
        level if level < 0.35 => color::CAUTION,
        _ => color::DATA,
    }
}

/// Draws in logical units.
pub struct Hud<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    /// The whole surface in logical units, starting at zero.
    pub area: Rect,
}

impl<'a> Hud<'a> {
    /// Fits the design into `window`, lying or upright, whichever shows it larger.
    pub fn new(painter: &'a Painter, window: Rect, long: f32, short: f32) -> Self {
        let lying = (window.width() / long).min(window.height() / short);
        let upright = (window.width() / short).min(window.height() / long);
        let scale = lying.max(upright);
        Self { painter, origin: window.min, scale, area: Rect::from_min_size(Pos2::ZERO, window.size() / scale) }
    }

    /// The same surface with everything `factor` times as large.
    pub fn zoomed(&self, factor: f32) -> Self {
        let area = Rect::from_min_size(Pos2::ZERO, self.area.size() / factor);
        Self { painter: self.painter, origin: self.origin, scale: self.scale * factor, area }
    }

    /// Whether the surface is wider than high.
    pub fn is_lying(&self) -> bool {
        self.area.width() >= self.area.height()
    }

    fn at(&self, point: Pos2) -> Pos2 {
        self.origin + point.to_vec2() * self.scale
    }

    fn rect(&self, rect: Rect) -> Rect {
        Rect::from_min_max(self.at(rect.min), self.at(rect.max))
    }

    fn galley(&self, text: &str, size: f32, weight: Weight, color: Color32, width: f32, rows: usize) -> Arc<Galley> {
        let format = TextFormat {
            font_id: FontId::proportional(size * self.scale),
            color,
            coords: VariationCoords::new([(b"wght", weight.value()), (b"wdth", 88.0)]),
            line_height: Some(size * self.scale * 1.2),
            ..Default::default()
        };
        let mut job = LayoutJob::single_section(text.to_owned(), format);
        job.wrap.max_width = width * self.scale;
        job.wrap.max_rows = rows;
        job.wrap.break_anywhere = rows == 1;
        self.painter.layout_job(job)
    }

    /// A single line. Returns its width.
    pub fn text(&self, at: Pos2, anchor: Align2, text: &str, size: f32, weight: Weight, color: Color32) -> f32 {
        let galley = self.galley(text, size, weight, color, f32::INFINITY, 1);
        let place = anchor.anchor_size(self.at(at), galley.size());
        let width = galley.size().x / self.scale;
        self.painter.galley(place.min, galley, color);
        width
    }

    #[expect(clippy::too_many_arguments, reason = "every caller needs all of them")]
    /// A single line that becomes smaller, and at last shorter, until it fits into `width`.
    pub fn fitted(&self, at: Pos2, anchor: Align2, text: &str, size: f32, weight: Weight, color: Color32, width: f32) {
        let natural = self.galley(text, size, weight, color, f32::INFINITY, 1).size().x / self.scale;
        let size = if natural > width { size * (width / natural).max(0.75) * 0.99 } else { size };
        let galley = self.galley(text, size, weight, color, width, 1);
        self.painter.galley(anchor.anchor_size(self.at(at), galley.size()).min, galley, color);
    }

    /// Running text in at most `rows` lines. Returns its height.
    pub fn paragraph(&self, at: Pos2, text: &str, size: f32, color: Color32, width: f32, rows: usize) -> f32 {
        let galley = self.galley(text, size, Weight::Normal, color, width, rows);
        let height = galley.size().y / self.scale;
        self.painter.galley(self.at(at), galley, color);
        height
    }

    /// A number whose digits all take the same width, so that running values do not jitter.
    /// `at` is the left end at half height. Returns the width.
    pub fn number(&self, at: Pos2, text: &str, size: f32, color: Color32) -> f32 {
        let cell = self.galley("0", size, Weight::Medium, color, f32::INFINITY, 1).size().x / self.scale;
        let mut x = at.x;
        for symbol in text.chars() {
            let galley = self.galley(symbol.encode_utf8(&mut [0; 4]), size, Weight::Medium, color, f32::INFINITY, 1);
            let natural = galley.size().x / self.scale;
            let width = if symbol.is_ascii_digit() { cell } else { natural };
            let place = self.at(pos2(x + (width - natural) / 2.0, at.y));
            self.painter.galley(place - vec2(0.0, galley.size().y / 2.0), galley, color);
            x += width;
        }
        x - at.x
    }

    /// A line in logical units.
    pub fn line(&self, from: Pos2, to: Pos2, width: f32, color: Color32) {
        self.painter.line_segment([self.at(from), self.at(to)], Stroke::new(width * self.scale, color));
    }

    /// A filled rectangle.
    pub fn fill(&self, rect: Rect, color: Color32) {
        self.painter.rect_filled(self.rect(rect), 0.0, color);
    }

    /// A filled circle.
    pub fn dot(&self, center: Pos2, radius: f32, color: Color32) {
        self.painter.circle_filled(self.at(center), radius * self.scale, color);
    }

    /// The outline of a circle.
    pub fn ring(&self, center: Pos2, radius: f32, width: f32, color: Color32) {
        self.painter.circle_stroke(self.at(center), radius * self.scale, Stroke::new(width * self.scale, color));
    }

    /// A filled convex shape.
    pub fn polygon(&self, points: &[Pos2], color: Color32) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }

    /// Part of a ring. Angles in degrees, clockwise from the top.
    pub fn arc(&self, center: Pos2, radius: f32, width: f32, from: f32, to: f32, color: Color32) {
        if to <= from {
            return;
        }
        let steps = ((to - from) / 3.0).ceil() as usize;
        let points = (0..=steps)
            .map(|step| {
                let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
                self.at(center + vec2(angle.sin(), -angle.cos()) * radius)
            })
            .collect();
        self.painter.add(Shape::line(points, Stroke::new(width * self.scale, color)));
    }

    /// Dark glass with light falling in from above and a faint grid of measuring points.
    pub fn backdrop(&self) {
        self.fill(self.area, color::BACKGROUND);
        let mut mesh = Mesh::default();
        let center = pos2(self.area.center().x, -self.area.height() * 0.1);
        let radius = self.area.size().max_elem() * 0.75;
        mesh.colored_vertex(self.at(center), color::GLOW);
        const STEPS: u32 = 48;
        for step in 0..=STEPS {
            let angle = step as f32 / STEPS as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(self.at(center + Vec2::angled(angle) * radius), Color32::TRANSPARENT);
            if step > 0 {
                mesh.add_triangle(0, step, step + 1);
            }
        }
        self.painter.add(Shape::mesh(mesh));
        let color = color::LINE.gamma_multiply(0.45);
        const GRID: f32 = 48.0;
        for row in 0..(self.area.height() / GRID).ceil() as i32 {
            for column in 0..(self.area.width() / GRID).ceil() as i32 {
                let point = pos2((column as f32 + 0.5) * GRID, (row as f32 + 0.5) * GRID);
                self.fill(Rect::from_center_size(point, vec2(5.0, 1.0)), color);
                self.fill(Rect::from_center_size(point, vec2(1.0, 5.0)), color);
            }
        }
    }

    /// A field with two cut corners. The fill runs from `top` to `bottom`.
    pub fn cut_rect(&self, rect: Rect, cut: f32, top: Color32, bottom: Color32, line: Color32) {
        let points = [
            rect.left_top(),
            pos2(rect.right() - cut, rect.top()),
            pos2(rect.right(), rect.top() + cut),
            rect.right_bottom(),
            pos2(rect.left() + cut, rect.bottom()),
            pos2(rect.left(), rect.bottom() - cut),
        ];
        let mut mesh = Mesh::default();
        for point in points {
            let share = (point.y - rect.top()) / rect.height().max(1.0);
            mesh.colored_vertex(self.at(point), top.lerp_to_gamma(bottom, share));
        }
        for corner in 1..5 {
            mesh.add_triangle(0, corner, corner + 1);
        }
        self.painter.add(Shape::mesh(mesh));
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.painter.add(Shape::closed_line(points, Stroke::new(1.2 * self.scale, line)));
    }

    /// A panel with a title. Returns the space for its content.
    pub fn panel(&self, rect: Rect, title: &str) -> Rect {
        self.cut_rect(rect, 20.0, color::RAISED.gamma_multiply(0.9), color::PANEL, color::LINE);
        for (corner, way) in [(rect.min, 1.0), (rect.max, -1.0)] {
            self.line(corner, corner + vec2(22.0 * way, 0.0), 2.5, color::EDGE);
            self.line(corner, corner + vec2(0.0, 22.0 * way), 2.5, color::EDGE);
        }
        let inner = rect.shrink2(vec2(24.0, 18.0));
        let middle = inner.top() + 11.0;
        self.fill(Rect::from_min_size(pos2(inner.left(), middle - 9.0), vec2(5.0, 18.0)), color::DATA);
        let width = self.text(
            pos2(inner.left() + 16.0, middle),
            Align2::LEFT_CENTER,
            &title.to_uppercase(),
            20.0,
            Weight::Bold,
            color::DATA,
        );
        self.line(pos2(inner.left() + width + 30.0, middle), pos2(inner.right(), middle), 1.0, color::LINE);
        Rect::from_min_max(pos2(inner.left(), inner.top() + 36.0), inner.max)
    }

    /// Slanted segments, lit up to `level`. The last one is lit in part, so small changes stay visible.
    pub fn segments(&self, rect: Rect, level: f32, color: Color32) {
        const GAP: f32 = 4.0;
        let slant = rect.height() * 0.6;
        let count = ((rect.width() - slant) / 15.0).floor().max(1.0);
        let step = (rect.width() - slant + GAP) / count;
        let part = |index: f32, share: f32, color: Color32| {
            let (left, width) = (rect.left() + index * step, (step - GAP) * share);
            self.polygon(
                &[
                    pos2(left + slant, rect.top()),
                    pos2(left + slant + width, rect.top()),
                    pos2(left + width, rect.bottom()),
                    pos2(left, rect.bottom()),
                ],
                color,
            );
        };
        for index in 0..count as u32 {
            let lit = (ratio(level) * count - index as f32).clamp(0.0, 1.0);
            if lit < 1.0 {
                part(index as f32, 1.0, color::LINE);
            }
            if lit > 0.0 {
                part(index as f32, lit, color);
            }
        }
    }

    /// A field with a short text: lit when `on`, dim otherwise.
    pub fn chip(&self, rect: Rect, label: &str, on: bool, accent: Color32) {
        let (fill, line, text) = if on {
            (color::BACKGROUND.lerp_to_gamma(accent, 0.28), accent, color::TEXT)
        } else {
            (color::PANEL, color::LINE, color::DIM.gamma_multiply(0.6))
        };
        self.cut_rect(rect, 8.0, fill, fill, line);
        let size = (rect.height() * 0.45).min(17.0);
        self.fitted(
            rect.center(),
            Align2::CENTER_CENTER,
            &label.to_uppercase(),
            size,
            Weight::Medium,
            text,
            rect.width() - 10.0,
        );
    }

    /// A light with its name. Nothing here can be pressed, so it must not look like a button.
    /// `fitted_out` tells whether the ship has the system at all.
    pub fn indicator(&self, cell: Rect, label: &str, on: bool, fitted_out: bool, accent: Color32) {
        let center = pos2(cell.left() + 9.0, cell.center().y);
        let text = if on {
            self.dot(center, 11.0, accent.gamma_multiply(0.18));
            self.dot(center, 6.0, accent);
            color::TEXT
        } else {
            self.ring(center, 5.5, 1.8, if fitted_out { color::EDGE } else { color::LINE });
            color::DIM.gamma_multiply(if fitted_out { 1.0 } else { 0.45 })
        };
        let at = pos2(cell.left() + 27.0, cell.center().y);
        self.fitted(at, Align2::LEFT_CENTER, label, 19.0, Weight::Medium, text, cell.width() - 28.0);
    }

    /// A small label.
    pub fn label(&self, at: Pos2, text: &str, width: f32) {
        self.fitted(at, Align2::LEFT_CENTER, &text.to_uppercase(), 16.0, Weight::Medium, color::DIM, width);
    }

    /// A label above a number with its unit. `at` is the top left corner; the reading is 62 high.
    pub fn reading(&self, at: Pos2, label: &str, value: &str, unit: &str, color: Color32, width: f32) {
        self.label(at + vec2(0.0, 9.0), label, width);
        let end = self.number(at + vec2(0.0, 42.0), value, 34.0, color);
        self.text(at + vec2(end + 7.0, 48.0), Align2::LEFT_CENTER, unit, 18.0, Weight::Normal, color::DIM);
    }

    /// Label on the left, value on the right, on one line at half height `y`.
    pub fn pair(&self, area: Rect, y: f32, label: &str, value: &str, color: Color32) {
        let half = area.width() / 2.0;
        self.label(pos2(area.left(), y), label, half - 6.0);
        self.fitted(pos2(area.right(), y), Align2::RIGHT_CENTER, value, 20.0, Weight::Medium, color, half - 6.0);
    }

    /// A pair with a gauge below it. The gauge is 44 high in total.
    pub fn gauge(&self, area: Rect, top: f32, label: &str, level: Option<f32>, color: Color32) {
        let text = level.map_or_else(|| crate::format::NO_DATA.to_owned(), crate::format::percent);
        self.pair(area, top + 10.0, label, &text, if color == color::DATA { color::TEXT } else { color });
        let bar = Rect::from_min_size(pos2(area.left(), top + 27.0), vec2(area.width(), 13.0));
        self.segments(bar, level.unwrap_or(0.0), color);
    }
}
