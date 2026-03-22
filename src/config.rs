use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct ConfigFile {
    pub default_rate: Option<f64>,
    pub currency: Option<String>,
}

pub struct Config {
    pub default_rate: f64,
    pub currency: String,
    pub db_path: PathBuf,
    pub config_path: PathBuf,
}

impl Config {
    pub fn load() -> Result<Self> {
        let dirs = directories::ProjectDirs::from("", "", "tracker")
            .context("could not determine home directory")?;

        let config_dir = dirs.config_dir();
        let data_dir = dirs.data_dir();

        std::fs::create_dir_all(config_dir)?;
        std::fs::create_dir_all(data_dir)?;

        let config_path = config_dir.join("config.toml");
        let db_path = data_dir.join("tracker.db");

        let file_config = if config_path.exists() {
            let contents = std::fs::read_to_string(&config_path)?;
            toml::from_str::<ConfigFile>(&contents)?
        } else {
            std::fs::write(
                &config_path,
                "# Tracker configuration\n# default_rate = 50.0\n# currency = \"USD\"\n",
            )?;
            ConfigFile {
                default_rate: None,
                currency: None,
            }
        };

        Ok(Config {
            default_rate: file_config.default_rate.unwrap_or(50.0),
            currency: file_config.currency.unwrap_or_else(|| "USD".into()),
            db_path,
            config_path,
        })
    }
}
