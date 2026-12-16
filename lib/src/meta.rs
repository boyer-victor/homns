use crate::{Params, ParamsError};
use serde::{Deserialize, Serialize};

pub const META_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    pub version: u32,
    pub lwe_n: usize,
    pub rows: usize,
    pub cols_per_record: usize,
    pub records: Vec<String>,
    pub digest: String,
    pub a_seed: String,
}

impl Meta {
    pub fn params(&self) -> Result<Params, ParamsError> {
        Params::new(self.rows, self.cols_per_record, self.records.len())
    }

    pub fn a_seed_bytes(&self) -> Option<[u8; 32]> {
        hex::decode(&self.a_seed).ok()?.try_into().ok()
    }
}
