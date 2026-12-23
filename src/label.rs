//! Classic label rendering: access-key underline, disabled embossing.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AnyElement, IntoElement, ParentElement, Styled, div, px, relative};

use crate::access_key;
use crate::metrics;
use crate::theme::{FONT_FAMILY, Rgb, Scheme};

/// A text label in the classic font. `&` marks the access key.
#[derive(Clone)]
pub struct Label {
    text: String,
    color: Option<Rgb>,
    bold: bool,
    disabled: bool,
    scheme: Scheme,
    size: f32,
}

impl Label {
    pub fn new(text: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            text: text.into(),
            color: None,
            bold: false,
            disabled: false,
            scheme,
            size: metrics::FONT_SIZE,
        }
    }

    pub fn color(mut self, color: Rgb) -> Self {
        self.color = Some(color);
        self
    }

    pub fn bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

fn spans(text: &str, color: Rgb, bold: bool, size: f32) -> AnyElement {
    let parsed = access_key::parse(text);
    let base = div()
        .flex()
        .flex_row()
        .font_family(FONT_FAMILY)
        .text_size(px(size))
        .line_height(relative(1.0))
        .text_color(color)
        .when(bold, |d| d.font_weight(gpui_kit::FontWeight::BOLD));
    match parsed.underline {
        None => base.child(parsed.text).into_any_element(),
        Some((start, end)) => base
            .child(parsed.text[..start].to_string())
            .child(div().underline().child(parsed.text[start..end].to_string()))
            .child(parsed.text[end..].to_string())
            .into_any_element(),
    }
}

impl IntoElement for Label {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        if self.disabled {
            // Embossed: white copy offset (+1,+1) behind gray text.
            div()
                .relative()
                .child(div().absolute().top(px(1.0)).left(px(1.0)).child(spans(
                    &self.text,
                    self.scheme.control_light_light,
                    self.bold,
                    self.size,
                )))
                .child(spans(
                    &self.text,
                    self.scheme.gray_text,
                    self.bold,
                    self.size,
                ))
                .into_any_element()
        } else {
            let color = self.color.unwrap_or(self.scheme.control_text);
            spans(&self.text, color, self.bold, self.size)
        }
    }
}
