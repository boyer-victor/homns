pub fn words_to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

pub fn bytes_to_words(bytes: &[u8]) -> Option<Vec<u32>> {
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect(),
    )
}

#[allow(dead_code)]
pub(crate) fn dot(a: &[u32], b: &[u32]) -> u32 {
    a.iter()
        .zip(b)
        .fold(0u32, |acc, (x, y)| acc.wrapping_add(x.wrapping_mul(*y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_round_trip_little_endian() {
        assert_eq!(words_to_bytes(&[1, 0x0403_0201]), [1, 0, 0, 0, 1, 2, 3, 4]);
        assert_eq!(
            bytes_to_words(&[1, 0, 0, 0, 1, 2, 3, 4]),
            Some(vec![1, 0x0403_0201])
        );
        assert_eq!(bytes_to_words(&[1, 2, 3]), None);
    }

    #[test]
    fn dot_wraps() {
        assert_eq!(dot(&[u32::MAX, 2], &[2, 3]), 4);
    }
}
