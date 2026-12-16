use crate::wire::{bytes_to_words, dot, words_to_bytes};
use crate::{DELTA_SHIFT, LENGTH_PREFIX_BYTES, LWE_N, Params, errors, matrix_row, secret};
use thiserror::Error;

const ROUNDING_OFFSET: u32 = 1 << (DELTA_SHIFT - 1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ClientError {
    #[error("hint is {actual} bytes, expected {expected}")]
    HintLength { expected: usize, actual: usize },
    #[error("record {record} out of range, database holds {records}")]
    RecordOutOfRange { record: usize, records: usize },
    #[error("answer is {actual} bytes, expected {expected}")]
    AnswerLength { expected: usize, actual: usize },
    #[error("recovered record is corrupt")]
    CorruptRecord,
}

#[derive(Debug, Clone)]
pub struct Client {
    params: Params,
    matrix: Vec<Vec<u32>>,
    hint: Vec<u32>,
}

impl Client {
    pub fn new(params: Params, a_seed: [u8; 32], hint: &[u8]) -> Result<Self, ClientError> {
        let expected = params.hint_len_bytes();
        let hint = bytes_to_words(hint)
            .filter(|_| hint.len() == expected)
            .ok_or(ClientError::HintLength {
                expected,
                actual: hint.len(),
            })?;
        let matrix = (0..params.cols())
            .map(|k| matrix_row(&a_seed, k as u32))
            .collect();
        Ok(Self {
            params,
            matrix,
            hint,
        })
    }

    pub fn query(&self, record: usize, query_seed: [u8; 32]) -> Result<Vec<u8>, ClientError> {
        let records = self.params.records();
        if record >= records {
            return Err(ClientError::RecordOutOfRange { record, records });
        }
        let cols = self.params.cols();
        let cols_per_record = self.params.cols_per_record();
        let mut words = Vec::with_capacity(cols_per_record * cols);
        for slot in 0..cols_per_record {
            let s = secret(&query_seed, slot as u32);
            let e = errors(&query_seed, slot as u32, cols);
            let target = record * cols_per_record + slot;
            words.extend(
                self.matrix
                    .iter()
                    .zip(&e)
                    .enumerate()
                    .map(|(k, (row, err))| {
                        let masked = dot(row, &s).wrapping_add(*err);
                        if k == target {
                            masked.wrapping_add(1 << DELTA_SHIFT)
                        } else {
                            masked
                        }
                    }),
            );
        }
        Ok(words_to_bytes(&words))
    }

    pub fn recover(&self, query_seed: [u8; 32], answer: &[u8]) -> Result<Vec<u8>, ClientError> {
        let expected = self.params.answer_len_bytes();
        let words = bytes_to_words(answer)
            .filter(|_| answer.len() == expected)
            .ok_or(ClientError::AnswerLength {
                expected,
                actual: answer.len(),
            })?;
        let rows = self.params.rows();
        let mut encoded = Vec::with_capacity(self.params.record_bytes());
        for (slot, slot_answer) in words.chunks_exact(rows).enumerate() {
            let s = secret(&query_seed, slot as u32);
            encoded.extend(
                slot_answer
                    .iter()
                    .zip(self.hint.as_chunks::<LWE_N>().0)
                    .map(|(a, hint_row)| {
                        let d = a.wrapping_sub(dot(hint_row, &s));
                        ((d.wrapping_add(ROUNDING_OFFSET) >> DELTA_SHIFT) as u8).wrapping_add(128)
                    }),
            );
        }
        let (prefix, content) = encoded.split_at(LENGTH_PREFIX_BYTES);
        let length = u32::from_le_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]) as usize;
        if length > self.params.record_capacity() {
            return Err(ClientError::CorruptRecord);
        }
        Ok(content[..length].to_vec())
    }
}
