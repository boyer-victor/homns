use crate::{CBD_ETA, LWE_N};
use sha3::digest::{ExtendableOutput, Update, XofReader};
use sha3::{Shake128, Shake256};

const ERROR_MASK: u128 = (1u128 << CBD_ETA) - 1;

fn read_words(reader: &mut impl XofReader, count: usize) -> Vec<u32> {
    let mut bytes = vec![0u8; count * 4];
    reader.read(&mut bytes);
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

pub fn matrix_row(a_seed: &[u8; 32], column: u32) -> Vec<u32> {
    let mut hasher = Shake128::default();
    hasher.update(b"homns/a/v1");
    hasher.update(a_seed);
    hasher.update(&column.to_le_bytes());
    read_words(&mut hasher.finalize_xof(), LWE_N)
}

pub fn secret(query_seed: &[u8; 32], slot: u32) -> Vec<u32> {
    let mut hasher = Shake256::default();
    hasher.update(b"homns/s/v1");
    hasher.update(query_seed);
    hasher.update(&slot.to_le_bytes());
    read_words(&mut hasher.finalize_xof(), LWE_N)
}

pub fn errors(query_seed: &[u8; 32], slot: u32, cols: usize) -> Vec<u32> {
    let mut hasher = Shake256::default();
    hasher.update(b"homns/e/v1");
    hasher.update(query_seed);
    hasher.update(&slot.to_le_bytes());
    let mut reader = hasher.finalize_xof();
    (0..cols)
        .map(|_| {
            let mut block = [0u8; 32];
            reader.read(&mut block);
            let mut lo = [0u8; 16];
            let mut hi = [0u8; 16];
            lo.copy_from_slice(&block[..16]);
            hi.copy_from_slice(&block[16..]);
            let x = u128::from_le_bytes(lo) & ERROR_MASK;
            let y = u128::from_le_bytes(hi) & ERROR_MASK;
            x.count_ones().wrapping_sub(y.count_ones())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_row_known_answer() {
        let row = matrix_row(&[7; 32], 3);
        assert_eq!(row.len(), 1024);
        assert_eq!(row[..4], [294566399, 2027110359, 3597347288, 2307454115]);
    }

    #[test]
    fn secret_known_answer() {
        let s = secret(&[9; 32], 2);
        assert_eq!(s.len(), 1024);
        assert_eq!(s[..4], [236076704, 2354022322, 3643540638, 3651892348]);
    }

    #[test]
    fn errors_known_answer() {
        let e: Vec<i32> = errors(&[9; 32], 2, 8)
            .into_iter()
            .map(|w| w as i32)
            .collect();
        assert_eq!(e, [-4, -2, -4, -3, -5, -4, -2, 6]);
    }

    #[test]
    fn errors_stay_within_eta() {
        assert!(
            errors(&[1; 32], 0, 4096)
                .into_iter()
                .all(|w| (w as i32).unsigned_abs() <= 82)
        );
    }
}
