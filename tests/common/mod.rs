//! Reads the texts back from what was painted.

// Each test program uses only a part of this.
#![allow(dead_code)]

pub mod pad;

use eframe::egui::{Color32, Pos2, Rect, Shape, epaint::ClippedShape};
use wingview::hud::color;

/// A painted text and where it stands.
#[derive(Debug)]
struct Text {
    text: String,
    rect: Rect,
    color: Color32,
}

/// All texts of one painted picture.
#[derive(Debug)]
pub struct Screen(Vec<Text>);

impl Screen {
    pub fn new(shapes: &[ClippedShape]) -> Self {
        let mut texts = Vec::new();
        for shape in shapes {
            collect(&shape.shape, &mut texts);
        }
        Self(texts)
    }

    /// Whether this text was painted. It has to be the whole text, not a part of it.
    pub fn shows(&self, text: &str) -> bool {
        self.0.iter().any(|found| found.text == text)
    }

    /// Whether this text was painted in the color of a panel title.
    pub fn is_title(&self, text: &str) -> bool {
        self.0.iter().any(|found| found.text == text && found.color == color::DATA)
    }

    /// The color of a text that is painted once.
    pub fn color(&self, text: &str) -> Color32 {
        self.find(text).color
    }

    /// The middle of a text that is painted once.
    pub fn place(&self, text: &str) -> Pos2 {
        self.find(text).rect.center()
    }

    /// The value on the right of a label, and its color.
    pub fn beside(&self, label: &str) -> (&str, Color32) {
        let label = self.find(label);
        let value = self
            .0
            .iter()
            .filter(|text| (text.rect.center().y - label.rect.center().y).abs() < 2.0)
            .filter(|text| text.rect.left() >= label.rect.right())
            .min_by(|a, b| a.rect.left().total_cmp(&b.rect.left()))
            .unwrap_or_else(|| panic!("nothing beside {label:?}"));
        (&value.text, value.color)
    }

    /// The number with its unit below a label, without spaces, and the color of the number.
    pub fn below(&self, label: &str) -> (String, Color32) {
        let label = self.find(label);
        let down = |text: &Text| text.rect.center().y - label.rect.center().y;
        let mut end = label.rect.left();
        let mut value = String::new();
        let mut first: Option<&Text> = None;
        // The digits are painted one by one from the left to the right.
        for text in &self.0 {
            let same_line = first.map_or((15.0..110.0).contains(&down(text)), |first| down(text) - down(first) < 30.0);
            if same_line && down(text) > 0.0 && (text.rect.left() - end).abs() < 20.0 {
                value.push_str(&text.text);
                end = text.rect.right();
                first.get_or_insert(text);
            }
        }
        (value, first.unwrap_or_else(|| panic!("nothing below {label:?}")).color)
    }

    fn find(&self, text: &str) -> &Text {
        let found: Vec<&Text> = self.0.iter().filter(|found| found.text == text).collect();
        assert_eq!(found.len(), 1, "{text:?} should be there once in {:?}", self.all());
        found[0]
    }

    fn all(&self) -> Vec<&str> {
        self.0.iter().map(|text| text.text.as_str()).collect()
    }
}

fn collect(shape: &Shape, texts: &mut Vec<Text>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, texts)),
        Shape::Text(shape) if !shape.galley.text().is_empty() => texts.push(Text {
            text: shape.galley.text().to_owned(),
            rect: shape.galley.rect.translate(shape.pos.to_vec2()),
            color: shape.galley.job.sections[0].format.color,
        }),
        _ => {}
    }
}
