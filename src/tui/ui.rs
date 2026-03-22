use ratatui::prelude::*;
use ratatui::widgets::*;

use super::app::{App, FormState, Mode, View};

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .split(f.area());

    draw_header(f, app, chunks[0]);

    match app.view {
        View::Entries => draw_entries(f, app, chunks[1]),
        View::Summary => draw_summary(f, app, chunks[1]),
    }

    draw_help(f, app, chunks[2]);

    match &app.mode {
        Mode::Add(form) => draw_form(f, "Add Entry", form),
        Mode::Timer(form) => draw_form(f, "Start Timer", form),
        Mode::ConfirmDelete => draw_confirm(f, app),
        Mode::Normal => {}
    }
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let timer_text = if let Some(timer) = &app.timer {
        let elapsed = app.timer_elapsed().unwrap_or_default();
        let secs = elapsed.as_secs();
        let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
        Span::styled(
            format!(
                " ⏱  {} — {:02}:{:02}:{:02} @ {:.2} {}/h",
                timer.task, h, m, s, timer.rate, app.config.currency
            ),
            Style::default().fg(Color::Green).bold(),
        )
    } else {
        Span::styled(" No active timer", Style::default().fg(Color::DarkGray))
    };

    let mut line_spans = vec![timer_text];

    if let Some((msg, t)) = &app.message {
        if t.elapsed().as_secs() < 4 {
            line_spans.push(Span::raw("  │  "));
            line_spans.push(Span::styled(msg.as_str(), Style::default().fg(Color::Yellow)));
        }
    }

    let block = Block::bordered()
        .title(" Tracker ")
        .title_style(Style::default().bold())
        .border_type(BorderType::Rounded);

    let paragraph = Paragraph::new(Line::from(line_spans)).block(block);
    f.render_widget(paragraph, area);
}

fn draw_entries(f: &mut Frame, app: &App, area: Rect) {
    let header = Row::new(["ID", "Task", "Hours", "Rate", "Total", "Note", "Date"])
        .style(Style::default().bold())
        .bottom_margin(1);

    let cur = &app.config.currency;
    let rows: Vec<Row> = app
        .entries
        .iter()
        .map(|e| {
            Row::new(vec![
                e.id.to_string(),
                e.task.clone(),
                format!("{:.1}", e.hours),
                format!("{:.2} {cur}", e.rate),
                format!("{:.2} {cur}", e.hours * e.rate),
                e.note.clone().unwrap_or_default(),
                e.created_at.clone(),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(5),
        Constraint::Min(15),
        Constraint::Length(7),
        Constraint::Length(12),
        Constraint::Length(14),
        Constraint::Min(10),
        Constraint::Length(19),
    ];

    let count = app.entries.len();
    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::bordered()
                .title(format!(" Entries ({count}) "))
                .border_type(BorderType::Rounded),
        )
        .row_highlight_style(Style::default().bg(Color::DarkGray).bold())
        .highlight_symbol("▶ ");

    let mut state = TableState::default().with_selected(Some(app.selected));
    f.render_stateful_widget(table, area, &mut state);
}

fn draw_summary(f: &mut Frame, app: &App, area: Rect) {
    let header = Row::new(["Task", "Hours", "Avg Rate", "Earned", "Entries"])
        .style(Style::default().bold())
        .bottom_margin(1);

    let cur = &app.config.currency;
    let rows: Vec<Row> = app
        .summaries
        .iter()
        .map(|s| {
            Row::new(vec![
                s.task.clone(),
                format!("{:.1}", s.total_hours),
                format!("{:.2} {cur}", s.avg_rate),
                format!("{:.2} {cur}", s.total_earned),
                s.entry_count.to_string(),
            ])
        })
        .collect();

    let total_hours: f64 = app.summaries.iter().map(|s| s.total_hours).sum();
    let total_earned: f64 = app.summaries.iter().map(|s| s.total_earned).sum();

    let widths = [
        Constraint::Min(15),
        Constraint::Length(8),
        Constraint::Length(14),
        Constraint::Length(14),
        Constraint::Length(9),
    ];

    let title = format!(
        " Summary — {:.1}h — {:.2} {cur} ",
        total_hours, total_earned,
    );

    let table = Table::new(rows, widths).header(header).block(
        Block::bordered()
            .title(title)
            .border_type(BorderType::Rounded),
    );

    f.render_widget(table, area);
}

fn draw_help(f: &mut Frame, app: &App, area: Rect) {
    let spans: Vec<Span> = match (&app.mode, &app.view) {
        (Mode::Normal, View::Entries) => help_spans(&[
            ("a", "add"),
            ("s", "start"),
            ("x", "stop"),
            ("d", "delete"),
            ("Tab", "summary"),
            ("q", "quit"),
        ]),
        (Mode::Normal, View::Summary) => help_spans(&[("Tab", "entries"), ("q", "quit")]),
        (Mode::Add(_) | Mode::Timer(_), _) => {
            help_spans(&[("Tab/↑↓", "navigate"), ("Enter", "submit"), ("Esc", "cancel")])
        }
        (Mode::ConfirmDelete, _) => help_spans(&[("y", "confirm"), ("any", "cancel")]),
    };

    let line = Line::from(spans);
    f.render_widget(Paragraph::new(line), area);
}

fn help_spans(items: &[(&str, &str)]) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    for (i, (key, desc)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", Style::default()));
        }
        spans.push(Span::styled(
            format!(" {key} "),
            Style::default().fg(Color::Black).bg(Color::DarkGray),
        ));
        spans.push(Span::styled(
            format!(" {desc}"),
            Style::default().fg(Color::Gray),
        ));
    }
    spans
}

fn draw_form(f: &mut Frame, title: &str, form: &FormState) {
    let field_count = form.fields.len() as u16;
    let height = field_count * 3 + 4;
    let width = 50u16;
    let area = popup_area(width, height, f.area());

    f.render_widget(Clear, area);

    let block = Block::bordered()
        .title(format!(" {title} "))
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Yellow));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut constraints: Vec<Constraint> = form.fields.iter().map(|_| Constraint::Length(3)).collect();
    constraints.push(Constraint::Min(1));

    let chunks = Layout::vertical(constraints).split(inner);

    for (i, field) in form.fields.iter().enumerate() {
        let is_active = i == form.active;
        let border_style = if is_active {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        let content = if field.value.is_empty() {
            Line::from(Span::styled(
                field.placeholder,
                Style::default().fg(Color::DarkGray).italic(),
            ))
        } else {
            Line::from(field.value.as_str())
        };

        let input = Paragraph::new(content).block(
            Block::bordered()
                .title(field.label)
                .border_style(border_style),
        );

        f.render_widget(input, chunks[i]);
    }

    let active_chunk = chunks[form.active];
    let cursor_x =
        (active_chunk.x + form.fields[form.active].value.len() as u16 + 1)
            .min(active_chunk.right().saturating_sub(1));
    let cursor_y = active_chunk.y + 1;
    f.set_cursor_position((cursor_x, cursor_y));

    if let Some(chunks_last) = chunks.last() {
        if let Some(err) = &form.error {
            let text = Paragraph::new(err.as_str()).style(Style::default().fg(Color::Red));
            f.render_widget(text, *chunks_last);
        } else {
            let text = Paragraph::new(" Enter submit · Esc cancel")
                .style(Style::default().fg(Color::DarkGray));
            f.render_widget(text, *chunks_last);
        }
    }
}

fn draw_confirm(f: &mut Frame, app: &App) {
    let area = popup_area(42, 7, f.area());
    f.render_widget(Clear, area);

    let task = app
        .entries
        .get(app.selected)
        .map(|e| e.task.as_str())
        .unwrap_or("?");
    let id = app
        .entries
        .get(app.selected)
        .map(|e| e.id)
        .unwrap_or(0);

    let text = format!("Delete #{id} \"{task}\"?\n\n(y)es  /  any key to cancel");

    let paragraph = Paragraph::new(text)
        .alignment(Alignment::Center)
        .block(
            Block::bordered()
                .title(" Confirm ")
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(Color::Red)),
        );

    f.render_widget(paragraph, area);
}

fn popup_area(width: u16, height: u16, area: Rect) -> Rect {
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
}
