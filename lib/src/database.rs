use crate::wire::{bytes_to_words, dot, words_to_bytes};
use crate::{LENGTH_PREFIX_BYTES, LWE_N, META_VERSION, Meta, Params, ParamsError, matrix_row};
use sha3::{Digest, Sha3_256};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DatabaseError {
    #[error(transparent)]
    Params(#[from] ParamsError),
    #[error("record {index} is {len} bytes, capacity is {capacity}")]
    RecordTooLarge {
        index: usize,
        len: usize,
        capacity: usize,
    },
    #[error("query is {actual} bytes, expected {expected}")]
    QueryLength { expected: usize, actual: usize },
}

#[derive(Debug, Clone)]
pub struct Database {
    params: Params,
    data: Vec<u8>,
    digest: [u8; 32],
    a_seed: [u8; 32],
}

fn center(byte: u8) -> u32 {
    (i32::from(byte) - 128) as u32
}

impl Database {
    pub fn from_records(
        rows: usize,
        cols_per_record: usize,
        records: &[&[u8]],
    ) -> Result<Self, DatabaseError> {
        let params = Params::new(rows, cols_per_record, records.len())?;
        let cols = params.cols();
        let mut data = vec![0u8; rows * cols];
        for (index, record) in records.iter().enumerate() {
            let capacity = params.record_capacity();
            if record.len() > capacity {
                return Err(DatabaseError::RecordTooLarge {
                    index,
                    len: record.len(),
                    capacity,
                });
            }
            let mut encoded = vec![0u8; params.record_bytes()];
            encoded[..LENGTH_PREFIX_BYTES].copy_from_slice(&(record.len() as u32).to_le_bytes());
            encoded[LENGTH_PREFIX_BYTES..LENGTH_PREFIX_BYTES + record.len()]
                .copy_from_slice(record);
            for (position, byte) in encoded.into_iter().enumerate() {
                let slot = position / rows;
                let row = position % rows;
                data[row * cols + index * cols_per_record + slot] = byte;
            }
        }
        let mut hasher = Sha3_256::new();
        hasher.update(b"homns/db/v1");
        hasher.update((rows as u32).to_le_bytes());
        hasher.update((cols_per_record as u32).to_le_bytes());
        hasher.update((records.len() as u32).to_le_bytes());
        hasher.update(&data);
        let digest: [u8; 32] = hasher.finalize().into();
        let mut seeder = Sha3_256::new();
        seeder.update(b"homns/seed/v1");
        seeder.update(digest);
        let a_seed: [u8; 32] = seeder.finalize().into();
        Ok(Self {
            params,
            data,
            digest,
            a_seed,
        })
    }

    pub fn params(&self) -> Params {
        self.params
    }

    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }

    pub fn a_seed(&self) -> [u8; 32] {
        self.a_seed
    }

    pub fn hint(&self) -> Vec<u8> {
        let rows = self.params.rows();
        let cols = self.params.cols();
        let mut hint = vec![0u32; rows * LWE_N];
        for k in 0..cols {
            let a_row = matrix_row(&self.a_seed, k as u32);
            for (i, hint_row) in hint.as_chunks_mut::<LWE_N>().0.iter_mut().enumerate() {
                let weight = center(self.data[i * cols + k]);
                for (h, a) in hint_row.iter_mut().zip(&a_row) {
                    *h = h.wrapping_add(weight.wrapping_mul(*a));
                }
            }
        }
        words_to_bytes(&hint)
    }

    pub fn answer(&self, query: &[u8]) -> Result<Vec<u8>, DatabaseError> {
        let expected = self.params.query_len_bytes();
        if query.len() != expected {
            return Err(DatabaseError::QueryLength {
                expected,
                actual: query.len(),
            });
        }
        let words = bytes_to_words(query).ok_or(DatabaseError::QueryLength {
            expected,
            actual: query.len(),
        })?;
        let cols = self.params.cols();
        let centered: Vec<u32> = self.data.iter().map(|b| center(*b)).collect();
        let answer: Vec<u32> = words
            .chunks_exact(cols)
            .flat_map(|slot_query| {
                centered
                    .chunks_exact(cols)
                    .map(move |row| dot(row, slot_query))
            })
            .collect();
        Ok(words_to_bytes(&answer))
    }

    pub fn meta(&self, records: Vec<String>) -> Meta {
        Meta {
            version: META_VERSION,
            lwe_n: LWE_N,
            rows: self.params.rows(),
            cols_per_record: self.params.cols_per_record(),
            records,
            digest: hex::encode(self.digest),
            a_seed: hex::encode(self.a_seed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bytes_to_words, words_to_bytes};

    fn sample() -> Database {
        Database::from_records(8, 2, &[b"alpha", b"bravo bravo", b""]).unwrap()
    }

    fn sha3_hex(bytes: &[u8]) -> String {
        use sha3::{Digest, Sha3_256};
        hex::encode(Sha3_256::digest(bytes))
    }

    #[test]
    fn digest_and_seed_known_answers() {
        let db = sample();
        assert_eq!(
            hex::encode(db.digest()),
            "09f538c7f31e3c0e4d4b4032bc6d07fba9906b1617d6b99ca4c08fc4d8bb1e61"
        );
        assert_eq!(
            hex::encode(db.a_seed()),
            "c3431c68fc5623f023572b53c2edd6cee6578dfe0f11987f8417a3ff7efd63f5"
        );
    }

    #[test]
    fn hint_known_answer() {
        let hint = sample().hint();
        assert_eq!(hint.len(), 32_768);
        assert_eq!(
            sha3_hex(&hint),
            "e1bca6cf100c87111b868c17b4b0ca7c55c2e77c316855a83eec24371c9084ef"
        );
    }

    #[test]
    fn noiseless_unit_query_returns_the_column() {
        let db = sample();
        let mut words = vec![0u32; db.params().query_len_bytes() / 4];
        words[2] = 1 << 24;
        let answer = bytes_to_words(&db.answer(&words_to_bytes(&words)).unwrap()).unwrap();
        let column = [0x0b, 0x00, 0x00, 0x00, b'b', b'r', b'a', b'v'];
        for (word, byte) in answer[..8].iter().zip(column) {
            assert_eq!(word >> 24, u32::from(byte ^ 0x80));
            assert_eq!(word & 0x00ff_ffff, 0);
        }
    }

    #[test]
    fn rejects_oversized_record_and_wrong_query_length() {
        let big = [0u8; 13];
        assert!(matches!(
            Database::from_records(8, 2, &[b"ok", &big]),
            Err(DatabaseError::RecordTooLarge {
                index: 1,
                len: 13,
                capacity: 12
            })
        ));
        assert!(matches!(
            sample().answer(&[0u8; 47]),
            Err(DatabaseError::QueryLength {
                expected: 48,
                actual: 47
            })
        ));
    }

    #[test]
    fn meta_carries_parameters_and_hex_identifiers() {
        let db = sample();
        let meta = db.meta(vec!["a".into(), "b".into(), "c".into()]);
        assert_eq!(meta.version, 1);
        assert_eq!(meta.lwe_n, 1024);
        assert_eq!(meta.params().unwrap(), db.params());
        assert_eq!(meta.a_seed_bytes(), Some(db.a_seed()));
        assert_eq!(meta.digest, hex::encode(db.digest()));
    }
}
