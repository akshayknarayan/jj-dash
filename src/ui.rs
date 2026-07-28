use std::time::Duration;

use crate::app::{App, Pane};
use ansi_to_tui::IntoText;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Text;
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(65),
            Constraint::Percentage(35),
            Constraint::Length(1),
        ])
        .split(frame.area());

    draw_pane(
        frame,
        chunks[0],
        "jj log",
        &app.log_text,
        app.log_scroll,
        app.focus == Pane::Log,
    );
    draw_pane(
        frame,
        chunks[1],
        "jj status",
        &app.status_text,
        app.status_scroll,
        app.focus == Pane::Status,
    );
    draw_footer(frame, chunks[2], app);
}

fn draw_pane(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    content: &str,
    scroll: u16,
    focused: bool,
) {
    let text: Text = content
        .into_text()
        .unwrap_or_else(|_| Text::raw(content.to_string()));

    let border_style = if focused {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let block = Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_style(border_style);

    let paragraph = Paragraph::new(text).block(block).scroll((scroll, 0));
    frame.render_widget(paragraph, area);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let refreshed = match app.last_refresh {
        Some(instant) => {
            let elapsed = instant.elapsed();
            if elapsed > Duration::from_secs(2) {
                format!(
                    "last refresh {:>4}ms ago (#{})",
                    elapsed.as_millis(),
                    app.refresh_count
                )
            } else {
                String::new()
            }
        }
        None => "waiting for first refresh...".to_string(),
    };

    let msg = if let Some(err) = &app.last_error {
        format!(" q quit | Tab switch pane | j/k scroll | r refresh  --  ERROR: {err}")
    } else {
        format!(" q quit | Tab switch pane | j/k scroll | r refresh  --  {refreshed}")
    };

    let style = if app.last_error.is_some() {
        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    frame.render_widget(Paragraph::new(msg).style(style), area);
}
