use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;

pub const CONFIG_PATH: &str = "config.toml";

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub port: u16,
    pub public_url: String,
    pub ip_header: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            port: 1234,
            public_url: "http://localhost:1234".into(),
            ip_header: String::new(),
        }
    }
}

pub fn load_config(path: &str) -> Result<Config, Box<dyn std::error::Error>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(toml::from_str(&text)?),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let cfg = Config::default();
            fs::write(path, toml::to_string_pretty(&cfg)?)?;
            Ok(cfg)
        }
        Err(e) => Err(e.into()),
    }
}
