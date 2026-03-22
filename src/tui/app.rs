use std::time::Instant;

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rusqlite::Connection;

use crate::config::Config;
use crate::db;
use crate::models::{ActiveTimer, Entry};

pub enum View {
    Entries,
    Summary,
}

pub enum Mode {
    Normal,
    Add(FormState),
    Timer(FormState),
    ConfirmDelete,
}

pub struct FormState {
    pub fields: Vec<FormField>,
    pub active: usize,
    pub error: Option<String>,
}

pub struct FormField {
    pub label: &'static str,
    pub value: String,
    pub placeholder: &'static str,
}

pub struct App {
    pub conn: Connection,
    pub config: Config,
    pub entries: Vec<Entry>,
    pub summaries: Vec<db::TaskSummary>,
    pub timer: Option<ActiveTimer>,
    pub selected: usize,
    pub mode: Mode,
    pub view: View,
    pub should_quit: bool,
    pub message: Option<(String, Instant)>,
}

impl App {
    pub fn new(conn: Connection, config: Config) -> Result<Self> {
        let mut app = Self {
            conn,
            config,
            entries: vec![],
            summaries: vec![],
            timer: None,
            selected: 0,
            mode: Mode::Normal,
            view: View::Entries,
            should_quit: false,
            message: None,
        };
        app.refresh()?;
        Ok(app)
    }

    pub fn refresh(&mut self) -> Result<()> {
        self.entries = db::list_entries(&self.conn, None)?;
        self.summaries = db::get_summary(&self.conn)?;
        self.timer = db::get_active_timer(&self.conn)?;
        if self.entries.is_empty() {
            self.selected = 0;
        } else {
            self.selected = self.selected.min(self.entries.len() - 1);
        }
        Ok(())
    }

    pub fn flash(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), Instant::now()));
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return;
        }

        if let Some((_, t)) = &self.message {
            if t.elapsed().as_secs() > 3 {
                self.message = None;
            }
        }

        match &self.mode {
            Mode::Normal => self.handle_normal(key),
            Mode::Add(_) | Mode::Timer(_) => self.handle_form(key),
            Mode::ConfirmDelete => self.handle_confirm(key),
        }
    }

    fn handle_normal(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,

            KeyCode::Char('a') => {
                let rate_default = format!("{}", self.config.default_rate);
                self.mode = Mode::Add(FormState {
                    fields: vec![
                        FormField { label: "Task", value: String::new(), placeholder: "task name" },
                        FormField { label: "Hours", value: String::new(), placeholder: "e.g. 3.5" },
                        FormField { label: "Rate", value: rate_default, placeholder: "hourly rate" },
                        FormField { label: "Note", value: String::new(), placeholder: "optional" },
                    ],
                    active: 0,
                    error: None,
                });
            }

            KeyCode::Char('s') => {
                if self.timer.is_some() {
                    self.flash("Timer already running — stop it first (x)");
                    return;
                }
                let rate_default = format!("{}", self.config.default_rate);
                self.mode = Mode::Timer(FormState {
                    fields: vec![
                        FormField { label: "Task", value: String::new(), placeholder: "task name" },
                        FormField { label: "Rate", value: rate_default, placeholder: "hourly rate" },
                        FormField { label: "Note", value: String::new(), placeholder: "optional" },
                    ],
                    active: 0,
                    error: None,
                });
            }

            KeyCode::Char('x') => {
                if let Some(timer) = &self.timer {
                    let id = timer.id;
                    match db::stop_timer(&self.conn, id) {
                        Ok(Some(entry_id)) => {
                            self.flash(format!("Timer stopped → entry #{entry_id}"));
                            let _ = self.refresh();
                        }
                        Ok(None) => self.flash("No active timer"),
                        Err(e) => self.flash(format!("Error: {e}")),
                    }
                } else {
                    self.flash("No active timer");
                }
            }

            KeyCode::Char('d') => {
                if !self.entries.is_empty() {
                    self.mode = Mode::ConfirmDelete;
                }
            }

            KeyCode::Down | KeyCode::Char('j') => {
                if !self.entries.is_empty() {
                    self.selected = (self.selected + 1).min(self.entries.len() - 1);
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.selected = self.selected.saturating_sub(1);
            }
            KeyCode::Home | KeyCode::Char('g') => self.selected = 0,
            KeyCode::End | KeyCode::Char('G') => {
                if !self.entries.is_empty() {
                    self.selected = self.entries.len() - 1;
                }
            }

            KeyCode::Tab | KeyCode::BackTab => {
                self.view = match self.view {
                    View::Entries => View::Summary,
                    View::Summary => View::Entries,
                };
            }

            _ => {}
        }
    }

    fn handle_form(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                return;
            }
            KeyCode::Enter => {
                self.submit_form();
                return;
            }
            _ => {}
        }

        let form = match &mut self.mode {
            Mode::Add(f) | Mode::Timer(f) => f,
            _ => return,
        };

        match key.code {
            KeyCode::Tab | KeyCode::Down => {
                form.active = (form.active + 1) % form.fields.len();
            }
            KeyCode::BackTab | KeyCode::Up => {
                form.active = form.active.checked_sub(1).unwrap_or(form.fields.len() - 1);
            }
            KeyCode::Backspace => {
                form.fields[form.active].value.pop();
                form.error = None;
            }
            KeyCode::Char(c) => {
                form.fields[form.active].value.push(c);
                form.error = None;
            }
            _ => {}
        }
    }

    fn submit_form(&mut self) {
        let is_add = matches!(self.mode, Mode::Add(_));
        let values: Vec<String> = match &self.mode {
            Mode::Add(f) | Mode::Timer(f) => {
                f.fields.iter().map(|ff| ff.value.trim().to_string()).collect()
            }
            _ => return,
        };

        if is_add {
            self.submit_add(&values);
        } else {
            self.submit_timer(&values);
        }
    }

    fn submit_add(&mut self, v: &[String]) {
        let task = &v[0];
        if task.is_empty() {
            self.set_form_error("Task name required");
            return;
        }
        let hours: f64 = match v[1].parse() {
            Ok(h) if h > 0.0 => h,
            _ => {
                self.set_form_error("Hours must be a positive number");
                return;
            }
        };
        let rate: f64 = match v[2].parse() {
            Ok(r) if r >= 0.0 => r,
            _ => {
                self.set_form_error("Rate must be a non-negative number");
                return;
            }
        };
        let note = if v[3].is_empty() { None } else { Some(v[3].as_str()) };

        match db::add_entry(&self.conn, task, hours, rate, note) {
            Ok(id) => {
                self.flash(format!("Added entry #{id}"));
                self.mode = Mode::Normal;
                let _ = self.refresh();
            }
            Err(e) => self.set_form_error(format!("Error: {e}")),
        }
    }

    fn submit_timer(&mut self, v: &[String]) {
        let task = &v[0];
        if task.is_empty() {
            self.set_form_error("Task name required");
            return;
        }
        let rate: f64 = match v[1].parse() {
            Ok(r) if r >= 0.0 => r,
            _ => {
                self.set_form_error("Rate must be a non-negative number");
                return;
            }
        };
        let note = if v[2].is_empty() { None } else { Some(v[2].as_str()) };

        match db::start_timer(&self.conn, task, rate, note) {
            Ok(_) => {
                self.flash(format!("Timer started: {task}"));
                self.mode = Mode::Normal;
                let _ = self.refresh();
            }
            Err(e) => self.set_form_error(format!("Error: {e}")),
        }
    }

    fn set_form_error(&mut self, msg: impl Into<String>) {
        if let Mode::Add(f) | Mode::Timer(f) = &mut self.mode {
            f.error = Some(msg.into());
        }
    }

    fn handle_confirm(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                if let Some(entry) = self.entries.get(self.selected) {
                    let id = entry.id;
                    match db::delete_entry(&self.conn, id) {
                        Ok(true) => {
                            self.flash(format!("Deleted entry #{id}"));
                            let _ = self.refresh();
                        }
                        Ok(false) => self.flash("Entry not found"),
                        Err(e) => self.flash(format!("Error: {e}")),
                    }
                }
                self.mode = Mode::Normal;
            }
            _ => self.mode = Mode::Normal,
        }
    }

    pub fn timer_elapsed(&self) -> Option<std::time::Duration> {
        let t = self.timer.as_ref()?;
        let start = chrono::NaiveDateTime::parse_from_str(&t.started_at, "%Y-%m-%d %H:%M:%S").ok()?;
        let now = chrono::Local::now().naive_local();
        (now - start).to_std().ok()
    }
}
