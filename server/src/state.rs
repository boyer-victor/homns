use crate::{Config, Record, RecordsError, load};
use axum::body::Bytes;
use homns::{Database, DatabaseError, Meta};
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct AppState {
    pub db: Database,
    pub meta: Meta,
    pub digest: String,
    pub hint: Bytes,
    pub meta_json: Bytes,
}

#[derive(Debug, Error)]
pub enum LoadError {
    #[error(transparent)]
    Records(#[from] RecordsError),
    #[error("record {title} is {len} bytes, capacity is {capacity}")]
    RecordTooLarge {
        title: String,
        len: usize,
        capacity: usize,
    },
    #[error(transparent)]
    Database(DatabaseError),
    #[error(transparent)]
    Encode(#[from] serde_json::Error),
}

impl AppState {
    pub fn load(config: &Config) -> Result<AppState, LoadError> {
        let records = load(&config.records_dir)?;
        let contents: Vec<&[u8]> = records.iter().map(|r| r.content.as_slice()).collect();
        let db = Database::from_records(config.rows, config.cols_per_record, &contents)
            .map_err(|error| too_large(error, &records))?;
        let titles = records.iter().map(|r| r.title.clone()).collect();
        let meta = db.meta(titles);
        let digest = meta.digest.clone();
        let hint = Bytes::from(db.hint());
        let meta_json = Bytes::from(serde_json::to_vec(&meta)?);
        Ok(AppState {
            db,
            meta,
            digest,
            hint,
            meta_json,
        })
    }
}

fn too_large(error: DatabaseError, records: &[Record]) -> LoadError {
    match error {
        DatabaseError::RecordTooLarge {
            index,
            len,
            capacity,
        } => LoadError::RecordTooLarge {
            title: records[index].title.clone(),
            len,
            capacity,
        },
        other => LoadError::Database(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn config(dir: &str) -> Config {
        Config {
            bind: "127.0.0.1:0".into(),
            static_dir: "static".into(),
            records_dir: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(dir),
            rows: 256,
            cols_per_record: 16,
        }
    }

    #[test]
    fn loads_fixture_records() {
        let state = AppState::load(&config("records")).unwrap();
        assert_eq!(
            state.meta.records,
            ["0001-alpha", "0002-bravo", "0003-charlie"]
        );
        assert_eq!(state.hint.len(), 1_048_576);
        assert_eq!(state.digest, state.meta.digest);
    }

    #[test]
    fn oversized_record_names_the_file() {
        assert!(matches!(
            AppState::load(&config("oversized")),
            Err(LoadError::RecordTooLarge { title, len: 4093, capacity: 4092 }) if title == "big"
        ));
    }
}
