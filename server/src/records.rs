use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub title: String,
    pub content: Vec<u8>,
}

#[derive(Debug, Error)]
pub enum RecordsError {
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("no .md or .txt records in {}", dir.display())]
    Empty { dir: PathBuf },
}

fn read_error(path: &Path) -> impl FnOnce(io::Error) -> RecordsError + '_ {
    move |source| RecordsError::Read {
        path: path.to_path_buf(),
        source,
    }
}

pub fn load(dir: &Path) -> Result<Vec<Record>, RecordsError> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).map_err(read_error(dir))? {
        let entry = entry.map_err(read_error(dir))?;
        let path = entry.path();
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let is_record_name = !name.starts_with('.')
            && matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("md" | "txt")
            );
        if is_record_name && entry.file_type().map_err(read_error(&path))?.is_file() {
            files.push((name.to_owned(), path));
        }
    }
    if files.is_empty() {
        return Err(RecordsError::Empty {
            dir: dir.to_path_buf(),
        });
    }
    files.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    files
        .into_iter()
        .map(|(_, path)| {
            let content = fs::read(&path).map_err(read_error(&path))?;
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_owned();
            Ok(Record { title, content })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn loads_md_and_txt_files_sorted_by_name() {
        let records = load(&fixtures("records")).unwrap();
        let titles: Vec<&str> = records.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["0001-alpha", "0002-bravo", "0003-charlie"]);
        assert_eq!(records[0].content, b"alpha\n");
    }

    #[test]
    fn directory_without_qualifying_files_is_an_error() {
        assert!(matches!(
            load(&fixtures("empty")),
            Err(RecordsError::Empty { .. })
        ));
    }
}
