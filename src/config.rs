use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct ConfigFile {
    backend_path: Option<String>,
}

pub struct Config {
    pub backend_path: PathBuf,
    pub projects_dir: PathBuf,
}

impl Config {
    pub fn resolve(backend_flag: Option<&str>) -> Result<Self> {
        let backend_path = Self::resolve_backend_path(backend_flag)?;
        let projects_dir = default_data_dir().join("projects");
        Ok(Self {
            backend_path,
            projects_dir,
        })
    }

    fn resolve_backend_path(flag: Option<&str>) -> Result<PathBuf> {
        if let Some(path) = flag {
            return Ok(PathBuf::from(path));
        }

        if let Ok(path) = std::env::var("SM_BACKEND_PATH") {
            if !path.is_empty() {
                return Ok(PathBuf::from(path));
            }
        }

        if let Some(config_dir) = dirs::config_dir() {
            let config_path = config_dir.join("sm-tui").join("config.toml");
            if config_path.exists() {
                let contents = std::fs::read_to_string(&config_path)
                    .context("Failed to read config file")?;
                let config: ConfigFile =
                    toml::from_str(&contents).context("Failed to parse config file")?;
                if let Some(path) = config.backend_path {
                    return Ok(PathBuf::from(path));
                }
            }
        }

        std::env::current_dir().context("Failed to get current directory")
    }
}

pub fn default_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sm-tui")
}
