use chrono::prelude::*;
use ratatui::{
    crossterm::event::{self, Event as CEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, ListState, Paragraph, TableState, Tabs, Wrap},
    DefaultTerminal,
};
use rusqlite::Connection;
use std::path::Path;
use std::str::FromStr;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

mod add;
use add::{
    get_add_err_text, get_add_ok_text, get_text_areas, new_item_from_text_areas, reset_text_areas,
    validate_text_areas,
};

mod db;
use db::*;

mod render;
use render::*;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ActiveBlock {
    Event,
    InstanceBlock,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ActivePopUp {
    Update,
    Delete,
    None,
}

#[derive(Debug, Clone, Default)]
pub struct Topic {
    name: String,
}

impl Topic {
    fn as_delete_paragraph(&self) -> Paragraph<'_> {
        let text = vec![
            Line::from(vec![Span::raw(format!(
                "Are you sure you want to DELETE Topic {} and ALL ITEMS belonging to this Topic",
                self.name
            ))]),
            Line::from(vec![Span::raw("Hit Enter to Confirm or Esc to cancel")]),
        ];

        Paragraph::new(text)
            .wrap(Wrap { trim: true })
            .style(Style::default().fg(Color::LightCyan))
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .style(Style::default().fg(Color::White))
                    .title("Delete Topic")
                    .border_type(BorderType::Plain),
            )
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    id: i64,
    name: String,
    topicname: String,
    isrecurring: u8,
    percentage: u8,
    timesfinished: u32,
    daylimit: u32,
    created: DateTime<Utc>,
}

#[derive(Debug, PartialEq)]
enum Confirm {
    No,
    Yes,
}

impl FromStr for Confirm {
    type Err = ();

    fn from_str(input: &str) -> Result<Confirm, Self::Err> {
        match input.to_lowercase().as_str() {
            "n" | "no" => Ok(Confirm::No),
            "y" | "yes" => Ok(Confirm::Yes),
            _ => Err(()),
        }
    }
}

impl Item {
    pub fn get_dot_vec(&self) -> String {
        let filled = (self.percentage.min(100) / 5) as usize;
        ["█".repeat(filled), "░".repeat(20 - filled)].concat()
    }

    fn increment_one(&mut self) {
        match self.isrecurring {
            0 => {
                if self.percentage + 1 < 100 {
                    self.percentage += 1;
                } else {
                    self.percentage = 100;
                    self.timesfinished = 1;
                }
            }
            1 => {
                if self.percentage + 1 < 100 {
                    self.percentage += 1;
                } else {
                    // Reaching 100% counts as one completion and starts over.
                    self.percentage = 0;
                    self.timesfinished += 1;
                }
            }
            _ => {}
        };
    }

    fn decrement_one(&mut self) {
        match self.isrecurring {
            0 => {
                self.percentage = self.percentage.saturating_sub(1);
                if self.percentage < 100 {
                    self.timesfinished = 0;
                }
            }
            1 => match self.timesfinished {
                0 => self.percentage = self.percentage.saturating_sub(1),
                _ => match self.percentage.checked_sub(1) {
                    Some(n) => self.percentage = n,
                    None => {
                        // Undo the last completion: back to 99%.
                        self.percentage = 99;
                        self.timesfinished -= 1;
                    }
                },
            },
            _ => {}
        };
    }

    fn finish_once(&mut self) {
        match self.isrecurring {
            0 => {
                self.percentage = 100;
                self.timesfinished = 1;
            }
            1 => {
                self.percentage = 0;
                self.timesfinished += 1;
            }
            _ => {}
        };
    }

    fn as_update_paragraph(&self) -> Paragraph<'_> {
        let text = vec![
            Line::from(vec![Span::raw(self.topicname.as_str())]),
            Line::from(vec![Span::raw(self.name.as_str())]),
            Line::from(vec![Span::raw("")]),
            Line::from(vec![Span::raw(format!(
                "{} : {}",
                self.get_dot_vec(),
                self.percentage
            ))]),
            Line::from(vec![Span::raw(format!(
                "Is Recurring? = {}  Times Finished = {}",
                if self.isrecurring == 1 { "Yes" } else { "No" },
                self.timesfinished
            ))]),
            Line::from(vec![Span::raw(
                "Change Progress with <- and -> Arrow Keys. Press Tab to Complete Item for full progression.",
            )]),
            Line::from(vec![Span::raw(
                "Press Enter to Update The Progress. Press Esc to Cancel.",
            )]),
        ];

        Paragraph::new(text)
            .wrap(Wrap { trim: true })
            .style(Style::default().fg(Color::LightCyan))
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .style(Style::default().fg(Color::White))
                    .title("Update Progress")
                    .border_type(BorderType::Plain),
            )
    }

    fn as_delete_paragraph(&self) -> Paragraph<'_> {
        let text = vec![
            Line::from(vec![Span::raw("Are you sure you want to DELETE:")]),
            Line::from(vec![Span::raw(self.name.as_str())]),
            Line::from(vec![Span::raw("Hit Enter to Confirm or Esc to Cancel")]),
        ];

        Paragraph::new(text)
            .wrap(Wrap { trim: true })
            .style(Style::default().fg(Color::LightCyan))
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .style(Style::default().fg(Color::White))
                    .title("Delete Item")
                    .border_type(BorderType::Plain),
            )
    }

    fn days_left(&self) -> String {
        if self.daylimit == 0 {
            return String::from("N/A");
        }
        let days_passed = Utc::now().signed_duration_since(self.created);
        let days_remaining = i64::from(self.daylimit) - days_passed.num_days();
        days_remaining.to_string()
    }
}

enum Event<I> {
    Input(I),
    Tick,
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum MenuItem {
    Home,
    Instances,
    Add,
}

impl From<MenuItem> for usize {
    fn from(input: MenuItem) -> usize {
        match input {
            MenuItem::Home => 0,
            MenuItem::Instances => 1,
            MenuItem::Add => 2,
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = default_db_path();
    if migrate_legacy_db(Path::new("var/fit.db"), &db_path)? {
        eprintln!("Copied var/fit.db to {}", db_path.display());
    }
    let conn = open_db(&db_path)?;

    // Sets up raw mode and the alternate screen, and restores the terminal
    // on panic. `restore` undoes it however `run` ends.
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &conn);
    ratatui::restore();
    result
}

fn run(
    terminal: &mut DefaultTerminal,
    conn: &Connection,
) -> Result<(), Box<dyn std::error::Error>> {
    let (tx, rx) = mpsc::channel();
    let tick_rate = Duration::from_millis(200);
    thread::spawn(move || {
        let mut last_tick = Instant::now();
        loop {
            let timeout = tick_rate
                .checked_sub(last_tick.elapsed())
                .unwrap_or_else(|| Duration::from_secs(0));

            if event::poll(timeout).expect("poll works") {
                if let CEvent::Key(key) = event::read().expect("can read events") {
                    // Windows also reports key releases; only act on presses.
                    if key.kind == KeyEventKind::Press && tx.send(Event::Input(key)).is_err() {
                        return;
                    }
                }
            }

            if last_tick.elapsed() >= tick_rate {
                if tx.send(Event::Tick).is_err() {
                    return;
                }
                last_tick = Instant::now();
            }
        }
    });

    let menu_titles = ["Home", "Topics", "Add", "Quit"];

    let mut active_menu_item = MenuItem::Home;
    let mut active_block = ActiveBlock::Event;

    let mut topic_list_state = ListState::default();
    topic_list_state.select(None);

    let mut item_list_state = TableState::default();
    item_list_state.select(Some(0));

    let mut item_count = 0;

    let mut text_areas = get_text_areas();

    let mut add_given_ok = false;

    let mut which: usize = 0;

    let mut active_popup = ActivePopUp::None;
    let mut selected_item = Item::default();
    let mut selected_topic = Topic::default();

    loop {
        terminal.draw(|frame| {
            let size = frame.area();
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .margin(2)
                .constraints(
                    [
                        Constraint::Length(3),
                        Constraint::Min(2),
                        Constraint::Length(3),
                    ]
                    .as_ref(),
                )
                .split(size);

            let footer = Paragraph::new("Highlight an Item and hit Enter to edit its progress. Hit Delete key on selected Item or Topic to delete them.")
                .style(Style::default().fg(Color::LightYellow))
                .alignment(Alignment::Center)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .style(Style::default().fg(Color::White))
                        .title("Updating Progress")
                        .border_type(BorderType::Plain),
                );

            let menu = menu_titles
                .iter()
                .map(|t| {
                    let (first, rest) = t.split_at(1);
                    Line::from(vec![
                        Span::styled(
                            first,
                            Style::default()
                                .fg(Color::Yellow)
                                .add_modifier(Modifier::UNDERLINED),
                        ),
                        Span::styled(rest, Style::default().fg(Color::White)),
                    ])
                })
                .collect::<Vec<Line>>();

            let tabs = Tabs::new(menu)
                .select(usize::from(active_menu_item))
                .block(Block::default().title("Menu").borders(Borders::ALL))
                .style(Style::default().fg(Color::White))
                .highlight_style(Style::default().fg(Color::Yellow))
                .divider(Span::raw("|"));

            frame.render_widget(tabs, chunks[0]);

            match active_menu_item {
                MenuItem::Home => frame.render_widget(render_home(), chunks[1]),
                MenuItem::Instances => {
                    let topic_chunks = Layout::default()
                        .direction(Direction::Horizontal)
                        .constraints(
                            [Constraint::Percentage(20), Constraint::Percentage(80)].as_ref(),
                        )
                        .split(chunks[1]);
                    let (left, selected_item_, selected_topic_, right) = render_topics(&topic_list_state, &item_list_state, conn, &active_block);

                    frame.render_stateful_widget(left, topic_chunks[0], &mut topic_list_state);
                    frame.render_stateful_widget(right, topic_chunks[1], &mut item_list_state);
                    match (active_block, active_popup) {
                        (ActiveBlock::InstanceBlock, ActivePopUp::Update) => {
                            let block = selected_item.as_update_paragraph();
                            let area = centered_popup(70, 9, size);
                            frame.render_widget(Clear, area);
                            frame.render_widget(block, area);
                        }

                        (ActiveBlock::InstanceBlock, ActivePopUp::Delete) => {
                            let block = selected_item.as_delete_paragraph();
                            let area = centered_popup(70, 6, size);
                            frame.render_widget(Clear, area);
                            frame.render_widget(block, area);
                        }

                        (ActiveBlock::Event, ActivePopUp::Delete) => {
                            let block = selected_topic.as_delete_paragraph();
                            let area = centered_popup(70, 6, size);
                            frame.render_widget(Clear, area);
                            frame.render_widget(block, area);
                        }

                        (ActiveBlock::Event, ActivePopUp::Update) => {}

                        (_, ActivePopUp::None) => {
                            selected_item = selected_item_;
                            selected_topic = selected_topic_;
                        }
                    }
                }
                MenuItem::Add => {
                    let cols = Layout::default()
                        .direction(Direction::Horizontal)
                        .constraints(
                            [
                                Constraint::Percentage(50),
                                Constraint::Percentage(50),
                            ]
                            .as_ref(),
                        )
                        .split(chunks[1]);
                    let layout_cols = Layout::default()
                        .direction(Direction::Vertical)
                        .constraints(
                            [
                                Constraint::Percentage(20),
                                Constraint::Percentage(20),
                                Constraint::Percentage(15),
                                Constraint::Percentage(15),
                                Constraint::Percentage(15),
                                Constraint::Percentage(15),
                            ]
                            .as_ref(),
                        )
                        .split(cols[0]);
                    for (ta, chunk) in text_areas.iter().zip(layout_cols.iter()) {
                        frame.render_widget(&ta.text_area, *chunk);
                    }
                    let helper_text = if !add_given_ok {
                        get_add_err_text()
                    } else {
                        get_add_ok_text()
                    };
                    frame.render_widget(helper_text, cols[1]);
                }
            }
            frame.render_widget(footer, chunks[2]);
        })?;

        match rx.recv()? {
            Event::Input(topic) => match (topic, active_menu_item, active_block, active_popup) {
                // Global Keys
                (
                    KeyEvent {
                        code: KeyCode::Char('q'),
                        modifiers: KeyModifiers::ALT,
                        ..
                    }
                    | KeyEvent {
                        code: KeyCode::End, ..
                    },
                    _,
                    _,
                    _,
                ) => {
                    break;
                }

                (
                    KeyEvent {
                        code: KeyCode::Char('h'),
                        modifiers: KeyModifiers::ALT,
                        ..
                    },
                    _,
                    _,
                    ActivePopUp::None,
                ) => active_menu_item = MenuItem::Home,

                (
                    KeyEvent {
                        code: KeyCode::Char('t'),
                        modifiers: KeyModifiers::ALT,
                        ..
                    }
                    | KeyEvent {
                        code: KeyCode::Home,
                        ..
                    },
                    _,
                    _,
                    ActivePopUp::None,
                ) => active_menu_item = MenuItem::Instances,

                (
                    KeyEvent {
                        code: KeyCode::Char('a'),
                        modifiers: KeyModifiers::ALT,
                        ..
                    }
                    | KeyEvent {
                        code: KeyCode::Insert,
                        ..
                    },
                    _,
                    _,
                    ActivePopUp::None,
                ) => active_menu_item = MenuItem::Add,

                // Instances - Event Block Keys
                (
                    KeyEvent {
                        code: KeyCode::Down,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::Event,
                    ActivePopUp::None,
                ) => {
                    if let Ok(e) = read_topics_from_db(conn) {
                        if !e.is_empty() {
                            let selected = topic_list_state.selected().unwrap_or(0);
                            if selected >= e.len() - 1 {
                                topic_list_state.select(Some(0));
                            } else {
                                topic_list_state.select(Some(selected + 1));
                            }
                        }
                    }
                }

                (
                    KeyEvent {
                        code: KeyCode::Up, ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::Event,
                    ActivePopUp::None,
                ) => {
                    if let Ok(e) = read_topics_from_db(conn) {
                        if !e.is_empty() {
                            let selected = topic_list_state.selected().unwrap_or(0);
                            if selected > 0 {
                                topic_list_state.select(Some(selected - 1));
                            } else {
                                topic_list_state.select(Some(e.len() - 1));
                            }
                        }
                    }
                }

                (
                    KeyEvent {
                        code: KeyCode::Right,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::Event,
                    ActivePopUp::None,
                ) => {
                    if let Ok(e) = read_topics_from_db(conn) {
                        if !e.is_empty() {
                            if let Some(sel_topic) = e.get(topic_list_state.selected().unwrap_or(0))
                            {
                                item_count = read_items_count_from_db(conn, &sel_topic.name)?;
                                if item_count > 0 {
                                    active_block = ActiveBlock::InstanceBlock;
                                    item_list_state.select(Some(0));
                                }
                            }
                        }
                    }
                }

                (
                    KeyEvent {
                        code: KeyCode::Delete,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::Event,
                    ActivePopUp::None,
                ) => {
                    active_popup = ActivePopUp::Delete;
                }

                (
                    KeyEvent {
                        code: KeyCode::Enter,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::Event,
                    ActivePopUp::Delete,
                ) => {
                    delete_topic(conn, &selected_topic)?;
                    active_popup = ActivePopUp::None;
                    if let Ok(e) = read_topics_from_db(conn) {
                        if e.is_empty() {
                            topic_list_state.select(None);
                        } else if let Some(selected) = topic_list_state.selected() {
                            if selected >= e.len() {
                                topic_list_state.select(Some(e.len() - 1));
                            }
                        }
                    }
                }

                // Instances - Instance Block Keys
                (
                    KeyEvent {
                        code: KeyCode::Down,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::None,
                ) => {
                    if let Some(selected) = item_list_state.selected() {
                        if item_count > 0 {
                            if selected >= item_count - 1 {
                                item_list_state.select(Some(0));
                            } else {
                                item_list_state.select(Some(selected + 1));
                            }
                        }
                    }
                }

                (
                    KeyEvent {
                        code: KeyCode::Up, ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::None,
                ) => {
                    if let Some(selected) = item_list_state.selected() {
                        if item_count > 0 {
                            if selected > 0 {
                                item_list_state.select(Some(selected - 1));
                            } else {
                                item_list_state.select(Some(item_count - 1));
                            }
                        }
                    }
                }

                (
                    KeyEvent {
                        code: KeyCode::Left,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::None,
                ) => {
                    active_block = ActiveBlock::Event;
                    let selected = topic_list_state.selected().unwrap_or(0);
                    topic_list_state.select(Some(selected));
                }

                (
                    KeyEvent {
                        code: KeyCode::Enter,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::None,
                ) => {
                    active_popup = ActivePopUp::Update;
                }

                (
                    KeyEvent {
                        code: KeyCode::Delete,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::None,
                ) => {
                    active_popup = ActivePopUp::Delete;
                }

                // Update Popup
                (
                    KeyEvent {
                        code: KeyCode::Right,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::Update,
                ) => {
                    selected_item.increment_one();
                }

                (
                    KeyEvent {
                        code: KeyCode::Left,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::Update,
                ) => {
                    selected_item.decrement_one();
                }

                (
                    KeyEvent {
                        code: KeyCode::Tab, ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::Update,
                ) => {
                    selected_item.finish_once();
                }

                (
                    KeyEvent {
                        code: KeyCode::Enter,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::Update,
                ) => {
                    update_item(conn, &selected_item)?;
                    active_popup = ActivePopUp::None;
                }

                // Delete Popup
                (
                    KeyEvent {
                        code: KeyCode::Enter,
                        ..
                    },
                    MenuItem::Instances,
                    ActiveBlock::InstanceBlock,
                    ActivePopUp::Delete,
                ) => {
                    delete_item(conn, &selected_item)?;
                    active_popup = ActivePopUp::None;
                    if let Ok(e) = read_topics_from_db(conn) {
                        if !e.is_empty() {
                            if let Some(sel_topic) = e.get(topic_list_state.selected().unwrap_or(0))
                            {
                                item_count = read_items_count_from_db(conn, &sel_topic.name)?;
                                if item_count == 0 {
                                    active_block = ActiveBlock::Event;
                                } else if let Some(selected) = item_list_state.selected() {
                                    if selected >= item_count {
                                        item_list_state.select(Some(item_count - 1));
                                    }
                                }
                            }
                        }
                    }
                }

                // Instances - For Both Popups
                (
                    KeyEvent {
                        code: KeyCode::Esc, ..
                    },
                    MenuItem::Instances,
                    _,
                    ActivePopUp::Update | ActivePopUp::Delete,
                ) => {
                    active_popup = ActivePopUp::None;
                }

                // Add Tab Keys
                (
                    KeyEvent {
                        code: KeyCode::Enter,
                        ..
                    },
                    MenuItem::Add,
                    _,
                    ActivePopUp::None,
                ) => {
                    if which + 1 >= text_areas.len() {
                        if let Some(new_item) = new_item_from_text_areas(&text_areas) {
                            insert_item(conn, &new_item)?;
                            reset_text_areas(&mut text_areas);
                            add_given_ok = validate_text_areas(&text_areas);
                            which = 0;
                        }
                    } else {
                        text_areas[which].inactivate();
                        which += 1;
                        text_areas[which].activate();
                    }
                }

                (
                    KeyEvent {
                        code: KeyCode::Esc, ..
                    },
                    MenuItem::Add,
                    _,
                    ActivePopUp::None,
                ) => {
                    text_areas[which].inactivate();
                    which = which.saturating_sub(1);
                    text_areas[which].activate();
                }

                (input, MenuItem::Add, _, ActivePopUp::None) => {
                    if text_areas[which].text_area.input(input) {
                        text_areas[which].validate();
                    }
                    add_given_ok = validate_text_areas(&text_areas);
                }
                _ => {}
            },
            Event::Tick => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(isrecurring: u8, percentage: u8, timesfinished: u32) -> Item {
        Item {
            isrecurring,
            percentage,
            timesfinished,
            ..Item::default()
        }
    }

    #[test]
    fn one_off_item_finishes_at_100() {
        let mut it = item(0, 98, 0);
        it.increment_one();
        assert_eq!((it.percentage, it.timesfinished), (99, 0));
        it.increment_one();
        assert_eq!((it.percentage, it.timesfinished), (100, 1));
        it.increment_one();
        assert_eq!((it.percentage, it.timesfinished), (100, 1));
        it.decrement_one();
        assert_eq!((it.percentage, it.timesfinished), (99, 0));
    }

    #[test]
    fn recurring_item_rolls_over_to_zero() {
        // Regression: rolling over used to set the progress to 1%.
        let mut it = item(1, 99, 2);
        it.increment_one();
        assert_eq!((it.percentage, it.timesfinished), (0, 3));
        it.decrement_one();
        assert_eq!((it.percentage, it.timesfinished), (99, 2));
    }

    #[test]
    fn progress_never_goes_below_zero() {
        let mut it = item(1, 0, 0);
        it.decrement_one();
        assert_eq!((it.percentage, it.timesfinished), (0, 0));
        let mut it = item(0, 0, 0);
        it.decrement_one();
        assert_eq!((it.percentage, it.timesfinished), (0, 0));
    }

    #[test]
    fn finish_once() {
        let mut it = item(0, 30, 0);
        it.finish_once();
        assert_eq!((it.percentage, it.timesfinished), (100, 1));
        let mut it = item(1, 30, 4);
        it.finish_once();
        assert_eq!((it.percentage, it.timesfinished), (0, 5));
    }

    #[test]
    fn progress_bar_has_fixed_width() {
        for p in [0, 1, 50, 99, 100] {
            assert_eq!(item(0, p, 0).get_dot_vec().chars().count(), 20);
        }
        assert_eq!(item(0, 50, 0).get_dot_vec().matches('█').count(), 10);
    }
}
