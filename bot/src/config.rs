//  Copyright (C) 2026 NodeByte LTD

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

use crate::Error;

pub static CONFIG: Lazy<Config> = Lazy::new(|| Config::load().expect("Failed to load config"));

const CONFIG_FILE: &str = "config.yaml";
const SAMPLE_FILE: &str = "config.yaml.sample";

/// Every config key can also be set through an environment variable (or a
/// `.env` file in the working directory) named `OCTOFLOW_BOT_<KEY>`, e.g.
/// `OCTOFLOW_BOT_TOKEN`. Environment values override `config.yaml`.
const ENV_PREFIX: &str = "OCTOFLOW_BOT_";

/// Config keys whose env value is a comma-separated list.
const LIST_KEYS: &[&str] = &["api_url"];

#[derive(Serialize, Deserialize)]
pub struct Config {
    pub database_url: String,
    pub token: String,
    pub api_url: Vec<String>,
    pub proxy_url: Option<String>,
    pub omniplex_token: Option<String>,
    /// Same shared secret as the webserver's `dashboard_internal_secret` -
    /// used only by /testevent to call the webserver's simulate endpoint.
    /// Left unset, /testevent just tells the user it isn't configured.
    pub dashboard_internal_secret: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            database_url: String::from(""),
            token: String::from(""),
            api_url: vec![String::from("https://v2.gitlogs.xyz")],
            proxy_url: Some(String::from("http://127.0.0.1:3219")),
            omniplex_token: None,
            dashboard_internal_secret: None,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, Error> {
        // Best effort: a read-only filesystem (common in containers) shouldn't stop the bot.
        if let Err(e) = write_sample() {
            println!("Could not write {SAMPLE_FILE}: {e}");
        }

        // Real environment variables take precedence over .env entries.
        match dotenvy::dotenv() {
            Ok(path) => println!("Loaded environment from {}", path.display()),
            Err(e) if e.not_found() => {}
            Err(e) => return Err(format!("Could not load .env: {e}").into()),
        }

        let mut values = match std::fs::read_to_string(CONFIG_FILE) {
            Ok(contents) => match serde_yaml::from_str::<Value>(&contents)? {
                Value::Mapping(m) => m,
                Value::Null => Mapping::new(),
                _ => return Err(format!("{CONFIG_FILE} must be a YAML mapping").into()),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("{CONFIG_FILE} not found, reading config from environment only");
                Mapping::new()
            }
            Err(e) => return Err(format!("Could not read {CONFIG_FILE}: {e}").into()),
        };

        apply_env_overrides(&mut values, |name| std::env::var(name).ok());

        let cfg: Config = serde_yaml::from_value(Value::Mapping(values)).map_err(|e| {
            format!("Invalid config ({e}). Set it in {CONFIG_FILE} or as {ENV_PREFIX}<KEY> env vars")
        })?;

        if cfg.api_url.is_empty() {
            return Err("At least one api URL must be provided".into());
        }

        Ok(cfg)
    }
}

fn write_sample() -> Result<(), Error> {
    std::fs::write(SAMPLE_FILE, serde_yaml::to_string(&Config::default())?)?;
    Ok(())
}

/// Overlays `OCTOFLOW_BOT_<KEY>` values onto the config mapping for every known
/// key. Empty values are treated as unset so blank compose/.env entries don't
/// clobber the YAML file.
fn apply_env_overrides(values: &mut Mapping, get: impl Fn(&str) -> Option<String>) {
    let keys = match serde_yaml::to_value(Config::default()) {
        Ok(Value::Mapping(m)) => m.into_iter().filter_map(|(k, _)| k.as_str().map(String::from)),
        _ => unreachable!("Config always serializes to a mapping"),
    };

    for key in keys {
        let Some(raw) = get(&format!("{ENV_PREFIX}{}", key.to_uppercase())) else {
            continue;
        };
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }

        let value = if LIST_KEYS.contains(&key.as_str()) {
            Value::Sequence(
                raw.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| Value::String(s.to_string()))
                    .collect(),
            )
        } else {
            Value::String(raw.to_string())
        };

        values.insert(Value::String(key), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn load_with(yaml: &str, env: &[(&str, &str)]) -> Result<Config, serde_yaml::Error> {
        let mut values = match serde_yaml::from_str::<Value>(yaml).unwrap() {
            Value::Mapping(m) => m,
            _ => Mapping::new(),
        };
        let env: HashMap<String, String> =
            env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        apply_env_overrides(&mut values, |name| env.get(name).cloned());
        serde_yaml::from_value(Value::Mapping(values))
    }

    #[test]
    fn env_only() {
        let cfg = load_with(
            "",
            &[
                ("OCTOFLOW_BOT_DATABASE_URL", "postgres://db"),
                ("OCTOFLOW_BOT_TOKEN", "tok"),
                ("OCTOFLOW_BOT_API_URL", "http://a, http://b"),
            ],
        )
        .unwrap();
        assert_eq!(cfg.database_url, "postgres://db");
        assert_eq!(cfg.token, "tok");
        assert_eq!(cfg.api_url, vec!["http://a", "http://b"]);
        assert_eq!(cfg.proxy_url, None);
    }

    #[test]
    fn env_overrides_yaml_and_empty_is_ignored() {
        let cfg = load_with(
            "database_url: postgres://yaml\ntoken: yaml-tok\napi_url: [http://yaml]\nproxy_url: http://proxy\n",
            &[("OCTOFLOW_BOT_TOKEN", "env-tok"), ("OCTOFLOW_BOT_PROXY_URL", "")],
        )
        .unwrap();
        assert_eq!(cfg.database_url, "postgres://yaml");
        assert_eq!(cfg.token, "env-tok");
        assert_eq!(cfg.api_url, vec!["http://yaml"]);
        assert_eq!(cfg.proxy_url.as_deref(), Some("http://proxy"));
    }

    #[test]
    fn missing_required_field_errors() {
        assert!(load_with("", &[("OCTOFLOW_BOT_TOKEN", "tok")]).is_err());
    }
}
