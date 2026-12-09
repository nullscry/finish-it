use rusqlite::Connection;

use ratatui::{
    layout::{Alignment, Constraint, Flex, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Cell, List, ListItem, ListState, Paragraph, Row, Table,
        TableState,
    },
};

use super::db::{read_items_from_db, read_topics_from_db};
use super::{Item, Topic};
use crate::ActiveBlock;

pub fn render_home<'a>() -> Paragraph<'a> {
    let home = Paragraph::new(vec![
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::styled(
            "Finish It!",
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![Span::raw(
            "A TUI application to track your progress in any one time or recurring task.",
        )]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![
            Span::raw("Use the "),
            Span::styled(
                "Topics tab (Alt+t or Home)",
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" to track, modify or delete your Topics and Items"),
        ]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![
            Span::raw("Use the "),
            Span::styled(
                "Add tab (Alt+a or Insert)",
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" to add new Topics and/or Items"),
        ]),
        Line::from(vec![Span::raw("")]),
        Line::from(vec![
            Span::raw("Use the "),
            Span::styled(
                "Quit tab (Alt+q or End)",
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" to quit Finish It"),
        ]),
    ])
    .alignment(Alignment::Center)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .style(Style::default().fg(Color::White))
            .title("Home")
            .border_type(BorderType::Plain),
    );
    home
}

pub fn render_topics<'a>(
    event_list_state: &ListState,
    item_list_state: &TableState,
    conn: &Connection,
    active_block: &ActiveBlock,
) -> (List<'a>, Item, Topic, Table<'a>) {
    let (list_highlight, table_highlight) = match active_block {
        ActiveBlock::Event => (Color::Red, Color::Yellow),
        ActiveBlock::InstanceBlock => (Color::Yellow, Color::Red),
    };
    let topics = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::White))
        .title("Topics")
        .border_type(BorderType::Plain);

    let event_list = read_topics_from_db(conn).expect("can fetch Topic list");

    let items: Vec<_> = event_list
        .iter()
        .map(|item| {
            ListItem::new(Line::from(vec![Span::styled(
                item.name.clone(),
                Style::default(),
            )]))
        })
        .collect();

    let selected_event = event_list
        .get(event_list_state.selected().unwrap_or(0))
        .unwrap_or(&Topic::default())
        .clone();

    let list = List::new(items).block(topics).highlight_style(
        Style::default()
            .bg(list_highlight)
            .fg(Color::Black)
            .add_modifier(Modifier::BOLD),
    );

    let item_list = read_items_from_db(conn, &selected_event.name).expect("can fetch Topic list");

    let selected_item = match item_list_state.selected() {
        Some(i) => match item_list.get(i) {
            Some(inst) => inst.to_owned(),
            None => Item::default(),
        },
        None => Item::default(),
    };

    let mut rows: Vec<Row<'a>> = Vec::new();
    for item in item_list {
        rows.push(Row::new(vec![
            Cell::from(Span::raw(item.id.to_string())),
            Cell::from(Span::raw(item.name.to_string())),
            Cell::from(Span::raw(item.get_dot_vec())),
            Cell::from(Span::raw(if item.isrecurring == 1 { "Y" } else { "N" })),
            Cell::from(Span::raw(item.percentage.to_string())),
            Cell::from(Span::raw(item.timesfinished.to_string())),
            Cell::from(Span::raw(item.days_left())),
            Cell::from(Span::raw(item.created.date_naive().to_string())),
        ]));
    }

    // Fixed columns sized to their headers (and the 20-cell progress bar);
    // the name gets whatever is left.
    let widths = [
        Constraint::Length(4),
        Constraint::Fill(1),
        Constraint::Length(20),
        Constraint::Length(10),
        Constraint::Length(11),
        Constraint::Length(11),
        Constraint::Length(9),
        Constraint::Length(10),
    ];

    let item_detail = Table::new(rows, widths)
        .header(Row::new(vec![
            Cell::from(Span::styled(
                "ID",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Cell::from(Span::styled(
                "Name",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Cell::from(Span::styled(
                "Progress",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Cell::from(Span::styled(
                "Recurring?",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Cell::from(Span::styled(
                "Completed %",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Cell::from(Span::styled(
                "Completed #",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Cell::from(Span::styled(
                "Days Left",
                Style::default().add_modifier(Modifier::BOLD),
            )),
            Cell::from(Span::styled(
                "Created At",
                Style::default().add_modifier(Modifier::BOLD),
            )),
        ]))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .style(Style::default().fg(Color::White))
                .title("Items")
                .border_type(BorderType::Plain),
        )
        .row_highlight_style(
            Style::default()
                .bg(table_highlight)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD),
        );

    (list, selected_item, selected_event, item_detail)
}

/// A popup `percent_x` wide and `height` rows tall, centered in `r`.
/// A fixed height keeps every line of the popup visible on short terminals.
pub fn centered_popup(percent_x: u16, height: u16, r: Rect) -> Rect {
    let [area] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(r);
    let [area] = Layout::horizontal([Constraint::Percentage(percent_x)])
        .flex(Flex::Center)
        .areas(area);
    area
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{init_schema, insert_item, NewItem};
    use crate::Item;
    use ratatui::{backend::TestBackend, widgets::Clear, Terminal};

    /// Draw with `draw` on a `width` x `height` test terminal and return the
    /// screen as text, one line per row.
    fn screen(width: u16, height: u16, draw: impl FnOnce(&mut ratatui::Frame)) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(draw).unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content()
            .chunks(usize::from(width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn items_table_shows_full_headers_and_progress_bar() {
        // Regression: percentage-based column widths truncated "Completed #"
        // and cut the 20-cell progress bar short.
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        insert_item(
            &conn,
            &NewItem {
                topic: "Books".into(),
                name: "Dune".into(),
                isrecurring: false,
                percentage: 100,
                timesfinished: 1,
                daylimit: 0,
            },
        )
        .unwrap();
        let mut topics = ListState::default();
        topics.select(Some(0));
        let mut items = TableState::default();
        items.select(Some(0));

        let text = screen(100, 6, |frame| {
            let (_, _, _, table) =
                render_topics(&topics, &items, &conn, &ActiveBlock::InstanceBlock);
            frame.render_stateful_widget(table, frame.area(), &mut items);
        });

        for header in [
            "Recurring?",
            "Completed %",
            "Completed #",
            "Days Left",
            "Created At",
        ] {
            assert!(text.contains(header), "missing {header:?} in\n{text}");
        }
        assert!(text.contains("Dune"), "{text}");
        assert!(text.contains(&"█".repeat(20)), "{text}");
    }

    #[test]
    fn update_popup_fits_common_terminal_sizes() {
        // Regression: the popup was 20% of the screen high, which cut off
        // the line telling you how to save.
        let item = Item {
            name: "A book with a fairly long title".into(),
            topicname: "Books".into(),
            percentage: 40,
            ..Item::default()
        };
        for (width, height) in [(80, 24), (100, 30), (140, 40)] {
            let text = screen(width, height, |frame| {
                let area = centered_popup(70, 9, frame.area());
                frame.render_widget(Clear, area);
                frame.render_widget(item.as_update_paragraph(), area);
            });
            for hint in ["Tab: complete", "Enter: save   Esc: cancel"] {
                assert!(
                    text.contains(hint),
                    "{width}x{height}: missing {hint:?}\n{text}"
                );
            }
        }
    }

    #[test]
    fn delete_popups_show_how_to_confirm() {
        let topic = Topic {
            name: "Things I keep meaning to read".into(),
        };
        let item = Item {
            name: "Dune".into(),
            ..Item::default()
        };
        for (width, height) in [(80, 24), (140, 40)] {
            let text = screen(width, height, |frame| {
                let area = centered_popup(70, 6, frame.area());
                frame.render_widget(topic.as_delete_paragraph(), area);
            });
            assert!(
                text.contains("Hit Enter to Confirm"),
                "{width}x{height}\n{text}"
            );
            let text = screen(width, height, |frame| {
                let area = centered_popup(70, 6, frame.area());
                frame.render_widget(item.as_delete_paragraph(), area);
            });
            assert!(
                text.contains("Hit Enter to Confirm"),
                "{width}x{height}\n{text}"
            );
        }
    }
}
