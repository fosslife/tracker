mod cli;
mod config;
mod db;
mod models;
mod tui;

use anyhow::Result;
use clap::Parser;
use tabled::{Table, settings::Style};

use cli::{Cli, Command};
use config::Config;
use models::{EntryRow, SummaryRow};

fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = Config::load()?;

    let Some(command) = cli.command else {
        return tui::run(cfg);
    };

    let conn = db::open(&cfg.db_path)?;

    match command {
        Command::Add {
            task,
            hours,
            rate,
            note,
        } => {
            let rate = rate.unwrap_or(cfg.default_rate);
            let total = hours * rate;
            let id = db::add_entry(&conn, &task, hours, rate, note.as_deref())?;
            println!(
                "Added entry #{id}: {task} — {hours}h × {rate} {cur}/h = {total:.2} {cur}",
                cur = cfg.currency
            );
        }

        Command::List { task } => {
            let entries = db::list_entries(&conn, task.as_deref())?;
            if entries.is_empty() {
                println!("No entries found.");
                return Ok(());
            }

            let rows: Vec<EntryRow> = entries
                .iter()
                .map(|e| EntryRow {
                    id: e.id,
                    task: e.task.clone(),
                    hours: format!("{:.1}", e.hours),
                    rate: format!("{:.2} {}", e.rate, cfg.currency),
                    total: format!("{:.2} {}", e.hours * e.rate, cfg.currency),
                    note: e.note.clone().unwrap_or_default(),
                    date: e.created_at.clone(),
                })
                .collect();

            let table = Table::new(rows).with(Style::rounded()).to_string();
            println!("{table}");
        }

        Command::Summary => {
            let summaries = db::get_summary(&conn)?;
            if summaries.is_empty() {
                println!("No entries yet.");
                return Ok(());
            }

            let rows: Vec<SummaryRow> = summaries
                .iter()
                .map(|s| SummaryRow {
                    task: s.task.clone(),
                    total_hours: format!("{:.1}", s.total_hours),
                    avg_rate: format!("{:.2} {}", s.avg_rate, cfg.currency),
                    total_earned: format!("{:.2} {}", s.total_earned, cfg.currency),
                    entries: s.entry_count,
                })
                .collect();

            let (total_hours, total_earned) = summaries
                .iter()
                .fold((0.0, 0.0), |(h, e), s| (h + s.total_hours, e + s.total_earned));

            let table = Table::new(rows).with(Style::rounded()).to_string();
            println!("{table}");
            println!(
                "\nTotal: {total_hours:.1}h — {total_earned:.2} {}",
                cfg.currency
            );
        }

        Command::Delete { id } => {
            if db::delete_entry(&conn, id)? {
                println!("Deleted entry #{id}.");
            } else {
                println!("No entry found with ID {id}.");
            }
        }

        Command::Config => {
            println!("Config file:   {}", cfg.config_path.display());
            println!("Database:      {}", cfg.db_path.display());
            println!("Default rate:  {:.2} {}/h", cfg.default_rate, cfg.currency);
            println!("Currency:      {}", cfg.currency);
        }
    }

    Ok(())
}
