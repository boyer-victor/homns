use thiserror::Error;

pub const LWE_N: usize = 1024;
pub const DELTA_SHIFT: u32 = 24;
pub const CBD_ETA: u32 = 82;
pub const MAX_COLS: usize = 4096;
pub const MAX_ROWS: usize = 4096;
pub const LENGTH_PREFIX_BYTES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    rows: usize,
    cols_per_record: usize,
    records: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ParamsError {
    #[error("rows, cols_per_record, and records must be non-zero")]
    ZeroDimension,
    #[error("record must hold more than the length prefix")]
    RecordTooSmall,
    #[error("{rows} rows exceeds maximum {max}")]
    TooManyRows { rows: usize, max: usize },
    #[error("{cols} columns exceeds maximum {max}")]
    TooManyColumns { cols: usize, max: usize },
}

impl Params {
    pub fn new(rows: usize, cols_per_record: usize, records: usize) -> Result<Self, ParamsError> {
        if rows == 0 || cols_per_record == 0 || records == 0 {
            return Err(ParamsError::ZeroDimension);
        }
        if rows.saturating_mul(cols_per_record) <= LENGTH_PREFIX_BYTES {
            return Err(ParamsError::RecordTooSmall);
        }
        if rows > MAX_ROWS {
            return Err(ParamsError::TooManyRows {
                rows,
                max: MAX_ROWS,
            });
        }
        let cols = cols_per_record.saturating_mul(records);
        if cols > MAX_COLS {
            return Err(ParamsError::TooManyColumns {
                cols,
                max: MAX_COLS,
            });
        }
        Ok(Self {
            rows,
            cols_per_record,
            records,
        })
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols_per_record(&self) -> usize {
        self.cols_per_record
    }

    pub fn records(&self) -> usize {
        self.records
    }

    pub fn cols(&self) -> usize {
        self.cols_per_record * self.records
    }

    pub fn record_bytes(&self) -> usize {
        self.rows * self.cols_per_record
    }

    pub fn record_capacity(&self) -> usize {
        self.record_bytes() - LENGTH_PREFIX_BYTES
    }

    pub fn hint_len_bytes(&self) -> usize {
        self.rows * LWE_N * 4
    }

    pub fn query_len_bytes(&self) -> usize {
        self.cols_per_record * self.cols() * 4
    }

    pub fn answer_len_bytes(&self) -> usize {
        self.cols_per_record * self.rows * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_dimensions() {
        let p = Params::new(256, 16, 4).unwrap();
        assert_eq!(p.cols(), 64);
        assert_eq!(p.record_bytes(), 4096);
        assert_eq!(p.record_capacity(), 4092);
        assert_eq!(p.hint_len_bytes(), 1_048_576);
        assert_eq!(p.query_len_bytes(), 4096);
        assert_eq!(p.answer_len_bytes(), 16_384);
    }

    #[test]
    fn rejects_invalid_dimensions() {
        assert_eq!(Params::new(0, 16, 4), Err(ParamsError::ZeroDimension));
        assert_eq!(Params::new(256, 0, 4), Err(ParamsError::ZeroDimension));
        assert_eq!(Params::new(256, 16, 0), Err(ParamsError::ZeroDimension));
        assert_eq!(Params::new(2, 2, 1), Err(ParamsError::RecordTooSmall));
        assert_eq!(
            Params::new(4097, 1, 1),
            Err(ParamsError::TooManyRows {
                rows: 4097,
                max: 4096
            })
        );
        assert_eq!(
            Params::new(256, 16, 257),
            Err(ParamsError::TooManyColumns {
                cols: 4112,
                max: 4096
            })
        );
    }
}
