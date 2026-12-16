use homns::Params;

const KIB: usize = 1024;
const MIB: usize = KIB * KIB;

pub fn format_bytes(bytes: usize) -> String {
    if bytes >= MIB {
        format!("{:.2} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.2} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} B")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transfer {
    pub hint: usize,
    pub query: usize,
    pub answer: usize,
}

impl Transfer {
    pub fn of(params: &Params) -> Transfer {
        Transfer {
            hint: params.hint_len_bytes(),
            query: params.query_len_bytes(),
            answer: params.answer_len_bytes(),
        }
    }
}

pub fn should_refetch(status: u16, already_retried: bool) -> bool {
    status == 409 && !already_retried
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_byte_counts() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(4096), "4.00 KiB");
        assert_eq!(format_bytes(1_048_576), "1.00 MiB");
    }

    #[test]
    fn transfer_sizes_follow_parameters() {
        let t = Transfer::of(&Params::new(256, 16, 4).unwrap());
        assert_eq!((t.hint, t.query, t.answer), (1_048_576, 4096, 16_384));
    }

    #[test]
    fn refetches_once_on_conflict_only() {
        assert!(should_refetch(409, false));
        assert!(!should_refetch(409, true));
        assert!(!should_refetch(400, false));
    }
}
