use std::path::PathBuf;
use thiserror::Error;

const DEFAULT_BIND: &str = "127.0.0.1:3210";
const DEFAULT_STATIC_DIR: &str = "static";
const DEFAULT_ROWS: usize = 256;
const DEFAULT_COLS_PER_RECORD: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub bind: String,
    pub static_dir: PathBuf,
    pub records_dir: PathBuf,
    pub rows: usize,
    pub cols_per_record: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("missing environment variable {0}")]
    Missing(&'static str),
    #[error("invalid value {value:?} for {name}")]
    Invalid { name: &'static str, value: String },
}

fn number(
    lookup: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: usize,
) -> Result<usize, ConfigError> {
    match lookup(name) {
        None => Ok(default),
        Some(value) => value
            .parse()
            .map_err(|_| ConfigError::Invalid { name, value }),
    }
}

impl Config {
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let records_dir = lookup("RECORDS_DIR").ok_or(ConfigError::Missing("RECORDS_DIR"))?;
        Ok(Config {
            bind: lookup("BIND").unwrap_or_else(|| DEFAULT_BIND.to_owned()),
            static_dir: lookup("STATIC_DIR")
                .unwrap_or_else(|| DEFAULT_STATIC_DIR.to_owned())
                .into(),
            records_dir: records_dir.into(),
            rows: number(&lookup, "ROWS", DEFAULT_ROWS)?,
            cols_per_record: number(&lookup, "COLS_PER_RECORD", DEFAULT_COLS_PER_RECORD)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn defaults_apply_when_only_records_dir_is_set() {
        let config = Config::from_lookup(lookup(&[("RECORDS_DIR", "/srv/posts")])).unwrap();
        assert_eq!(config.bind, "127.0.0.1:3210");
        assert_eq!(config.static_dir, PathBuf::from("static"));
        assert_eq!(config.records_dir, PathBuf::from("/srv/posts"));
        assert_eq!((config.rows, config.cols_per_record), (256, 16));
    }

    #[test]
    fn records_dir_is_required_and_numbers_are_validated() {
        assert!(matches!(
            Config::from_lookup(lookup(&[])),
            Err(ConfigError::Missing("RECORDS_DIR"))
        ));
        assert!(matches!(
            Config::from_lookup(lookup(&[("RECORDS_DIR", "x"), ("ROWS", "many")])),
            Err(ConfigError::Invalid { name: "ROWS", .. })
        ));
    }
}
