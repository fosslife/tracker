use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "tracker", about = "Freelance time & earnings tracker", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Add a time entry
    Add {
        /// Task name
        #[arg(short, long)]
        task: String,

        /// Hours worked
        #[arg(short = 'H', long)]
        hours: f64,

        /// Hourly rate (uses default from config if omitted)
        #[arg(short, long)]
        rate: Option<f64>,

        /// Optional note
        #[arg(short, long)]
        note: Option<String>,
    },

    /// List time entries
    List {
        /// Filter by task name (partial match)
        #[arg(short, long)]
        task: Option<String>,
    },

    /// Show summary grouped by task
    Summary,

    /// Delete an entry by ID
    Delete {
        /// Entry ID to delete
        id: i64,
    },

    /// Show config and data paths
    Config,
}
