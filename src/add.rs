use std::str::FromStr;

use ratatui_textarea::{CursorMove, TextArea};

use ratatui::{
    layout::Alignment,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

use crate::Confirm;
use crate::db::NewItem;
pub enum AreaType {
    UInt,
    Percentage,
    Confirm,
    String,
}

pub struct TextAreaContainer<'a> {
    pub text_area: TextArea<'a>,
    pub title: String,
    ok: bool,
    area_type: AreaType,
}

impl TextAreaContainer<'_> {
    pub fn new(title: String, area_type: AreaType) -> Self {
        Self {
            text_area: TextArea::default(),
            title,
            ok: false,
            area_type,
        }
    }
    pub fn initialize_title(&mut self) {
        let b = self
            .text_area
            .block()
            .cloned()
            .unwrap_or_else(|| Block::default().borders(Borders::ALL));
        self.text_area
            .set_block(b.style(Style::default()).title(self.title.to_string()));
    }

    pub fn clear_text(&mut self) {
        self.text_area.move_cursor(CursorMove::Head);
        self.text_area.delete_line_by_end();
        self.ok = false;
    }

    pub fn inactivate(&mut self) {
        self.text_area.set_cursor_line_style(Style::default());
        self.text_area.set_cursor_style(Style::default());
        let b = self
            .text_area
            .block()
            .cloned()
            .unwrap_or_else(|| Block::default().borders(Borders::ALL));
        self.text_area
            .set_block(b.style(Style::default().fg(Color::DarkGray)));
    }

    pub fn activate(&mut self) {
        self.text_area
            .set_cursor_line_style(Style::default().add_modifier(Modifier::UNDERLINED));
        self.text_area
            .set_cursor_style(Style::default().add_modifier(Modifier::REVERSED));
        let b = self
            .text_area
            .block()
            .cloned()
            .unwrap_or_else(|| Block::default().borders(Borders::ALL));
        self.text_area.set_block(b.style(Style::default()));
    }

    fn set_border_error(&mut self) {
        self.text_area
            .set_style(Style::default().fg(Color::LightRed));
    }

    fn set_border_ok(&mut self) {
        self.text_area
            .set_style(Style::default().fg(Color::LightGreen));
    }

    pub fn validate(&mut self) {
        self.ok = match self.area_type {
            AreaType::UInt => self.validate_value_uint(),
            AreaType::Percentage => self.validate_value_float(),
            AreaType::Confirm => self.validate_value_confirm(),
            AreaType::String => self.validate_value_string(),
        }
    }

    fn validate_value_string(&mut self) -> bool {
        if !self.text().is_empty() {
            self.set_border_ok();
            true
        } else {
            self.set_border_error();
            false
        }
    }

    fn validate_value_float(&mut self) -> bool {
        match self.text().parse::<u8>() {
            Ok(x) => match x {
                0..=100 => {
                    self.set_border_ok();
                    true
                }
                _ => {
                    self.set_border_error();
                    false
                }
            },
            Err(_) => {
                self.set_border_error();
                false
            }
        }
    }

    fn validate_value_uint(&mut self) -> bool {
        match self.text().parse::<u32>() {
            Ok(_) => {
                self.set_border_ok();
                true
            }
            Err(_) => {
                self.set_border_error();
                false
            }
        }
    }

    fn validate_value_confirm(&mut self) -> bool {
        match Confirm::from_str(self.text()) {
            Ok(_) => {
                self.set_border_ok();
                true
            }
            Err(_) => {
                self.set_border_error();
                false
            }
        }
    }

    fn text(&self) -> &str {
        self.text_area
            .lines()
            .first()
            .map_or("", |line| line.trim())
    }
}

pub fn get_text_areas() -> [TextAreaContainer<'static>; 6] {
    let mut text_areas = [
        TextAreaContainer::new("Topic Name".to_string(), AreaType::String),
        TextAreaContainer::new("Item Name".to_string(), AreaType::String),
        TextAreaContainer::new("Is Recurring? (Yes OR No)".to_string(), AreaType::Confirm),
        TextAreaContainer::new("% Completed [0, 100]".to_string(), AreaType::Percentage),
        TextAreaContainer::new("# Completed [0, ...]".to_string(), AreaType::UInt),
        TextAreaContainer::new("Day Limit [0, ...]".to_string(), AreaType::UInt),
    ];

    for ta in text_areas.iter_mut() {
        ta.initialize_title();
    }

    text_areas[0].activate();
    for ta in text_areas.iter_mut().skip(1) {
        ta.inactivate();
    }

    text_areas
}

/// Turn a completely valid form into a [`NewItem`], or `None` if any field
/// is missing or invalid.
pub fn new_item_from_text_areas(text_areas: &[TextAreaContainer<'static>; 6]) -> Option<NewItem> {
    if !validate_text_areas(text_areas) {
        return None;
    }
    let [topic, name, recurring, percentage, timesfinished, daylimit] = text_areas;
    Some(NewItem {
        topic: topic.text().to_string(),
        name: name.text().to_string(),
        isrecurring: Confirm::from_str(recurring.text()).ok()? == Confirm::Yes,
        percentage: percentage.text().parse().ok()?,
        timesfinished: timesfinished.text().parse().ok()?,
        daylimit: daylimit.text().parse().ok()?,
    })
}

/// Clear the form after an item was added, and focus the first box.
pub fn reset_text_areas(text_areas: &mut [TextAreaContainer<'static>; 6]) {
    for ta in text_areas.iter_mut() {
        ta.clear_text();
        ta.inactivate();
        ta.validate();
    }
    text_areas[0].activate();
}

pub fn validate_text_areas(text_areas: &[TextAreaContainer<'static>; 6]) -> bool {
    text_areas.iter().all(|ta| ta.ok)
}

pub fn get_add_err_text() -> Paragraph<'static> {
    let err_text = vec![
        Line::from(vec![Span::raw("Fill out the form to the left")]),
        Line::from(vec![Span::raw(
            "until all the text in the boxes turns green, including this one.",
        )]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw(
            "Type out your desired new Item as laid out by the boxes.",
        )]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw(
            "The rest all show which values are allowed next to their names.",
        )]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw("Blank inputs are not accepted.")]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw(
            "Press Enter key when you are done with a box to move on to the next one.",
        )]),
        Line::from(vec![Span::raw("Press Esc key to go back one box")]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw(
            "When everything is green and you are given the ok, ",
        )]),
        Line::from(vec![Span::raw(
            "press Enter key at the last box to add your new item!",
        )]),
    ];
    let err_color = Color::LightRed;

    Paragraph::new(err_text)
        .wrap(Wrap { trim: true })
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .style(Style::default().fg(err_color))
                .title("Instructions")
                .border_type(BorderType::Plain),
        )
}

pub fn get_add_ok_text() -> Paragraph<'static> {
    let ok_text = vec![
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw("Everything is in order!")]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw(
            "Confirm your item by pressing the Enter key when the last box is selected.",
        )]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw(
            "You can see your new addition by going back to the Topics tab (Alt+t or Home) after adding it.",
        )]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw("")]),
    ];
    let ok_color = Color::LightGreen;

    Paragraph::new(ok_text)
        .wrap(Wrap { trim: true })
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .style(Style::default().fg(ok_color))
                .title("Instructions")
                .border_type(BorderType::Plain),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type `values` into a fresh form, one per box, the way the Add tab does.
    fn filled_form(values: [&str; 6]) -> [TextAreaContainer<'static>; 6] {
        let mut form = get_text_areas();
        for (ta, value) in form.iter_mut().zip(values) {
            ta.text_area.insert_str(value);
            ta.validate();
        }
        form
    }

    #[test]
    fn valid_form_becomes_new_item() {
        let form = filled_form(["  Books ", "Dune", "YES", "40", "2", "30"]);
        assert!(validate_text_areas(&form));
        assert_eq!(
            new_item_from_text_areas(&form),
            Some(NewItem {
                topic: "Books".into(),
                name: "Dune".into(),
                isrecurring: true,
                percentage: 40,
                timesfinished: 2,
                daylimit: 30,
            })
        );
    }

    #[test]
    fn recurring_accepts_y_yes_n_no_in_any_case() {
        for (answer, expected) in [("y", true), ("Yes", true), ("N", false), ("no", false)] {
            let form = filled_form(["Books", "Dune", answer, "0", "0", "0"]);
            assert_eq!(
                new_item_from_text_areas(&form).map(|item| item.isrecurring),
                Some(expected),
                "answer {answer:?}"
            );
        }
    }

    #[test]
    fn invalid_forms_are_rejected() {
        let cases = [
            ["", "Dune", "y", "40", "0", "0"],     // empty topic
            ["Books", "   ", "y", "40", "0", "0"], // blank name
            ["Books", "Dune", "maybe", "40", "0", "0"],
            ["Books", "Dune", "y", "101", "0", "0"], // over 100%
            ["Books", "Dune", "y", "-1", "0", "0"],
            ["Books", "Dune", "y", "4.5", "0", "0"],
            ["Books", "Dune", "y", "40", "many", "0"],
            ["Books", "Dune", "y", "40", "0", "-3"],
        ];
        for values in cases {
            let form = filled_form(values);
            assert!(!validate_text_areas(&form), "accepted {values:?}");
            assert_eq!(new_item_from_text_areas(&form), None, "accepted {values:?}");
        }
    }

    #[test]
    fn untouched_form_is_not_valid() {
        assert!(!validate_text_areas(&get_text_areas()));
    }

    #[test]
    fn reset_clears_the_form() {
        let mut form = filled_form(["Books", "Dune", "y", "40", "0", "0"]);
        reset_text_areas(&mut form);
        assert!(form.iter().all(|ta| ta.text().is_empty()));
        assert!(!validate_text_areas(&form));
    }
}
