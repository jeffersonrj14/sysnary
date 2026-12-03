use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub interval_secs: u64,
    pub thresholds: Thresholds,
    pub alerts: Alerts,
    pub services: Vec<Service>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct Thresholds {
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub swap_percent: f32,
    pub disk_percent: f32,
    pub load_per_core: f64,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct Alerts {
    pub webhook_url: Option<String>,
    pub telegram_bot_token: Option<String>,
    pub telegram_chat_id: Option<String>,
    pub cooldown_secs: u64,
    pub consecutive: u32,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Service {
    Tcp {
        name: String,
        host: String,
        port: u16,
    },
    Http {
        name: String,
        url: String,
        expect_status: Option<u16>,
    },
}

impl Default for Config {
    fn default() -> Self {
        Self {
            interval_secs: 30,
            thresholds: Thresholds::default(),
            alerts: Alerts::default(),
            services: Vec::new(),
        }
    }
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            cpu_percent: 90.0,
            mem_percent: 90.0,
            swap_percent: 80.0,
            disk_percent: 90.0,
            load_per_core: 2.0,
        }
    }
}

impl Default for Alerts {
    fn default() -> Self {
        Self {
            webhook_url: None,
            telegram_bot_token: None,
            telegram_chat_id: None,
            cooldown_secs: 1800,
            consecutive: 3,
        }
    }
}

pub fn load(explicit: Option<&Path>) -> Result<Config> {
    let path: Option<PathBuf> = match explicit {
        Some(p) => Some(p.to_path_buf()),
        None => ["sysnary.toml", "/etc/sysnary/config.toml"]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.exists()),
    };
    match path {
        Some(p) => {
            let text = std::fs::read_to_string(&p)
                .with_context(|| format!("cannot read config {}", p.display()))?;
            toml::from_str(&text).with_context(|| format!("invalid config {}", p.display()))
        }
        None => Ok(Config::default()),
    }
}
