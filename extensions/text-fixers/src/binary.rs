//! Decide whether a buffer is text the fixers may rewrite.
//!
//!
//! Unlike git's 8 KiB NUL sniff, the whole buffer is inspected (a PDF or tar
//! can start with a long text run, and `fix_trailing` would corrupt its
//! payload), and valid UTF-8 is required, ruling out NUL-free binary formats.
//! A latin-1 file is left unfixed: not fixing is recoverable, corrupting is not.

/// Whether `bytes` is text the fixers may safely rewrite.
///
/// Empty input is text.
#[must_use]
pub fn is_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_text() {
        assert!(is_text(b""));
    }

    #[test]
    fn ascii_is_text() {
        assert!(is_text(b"hello\nworld\n"));
    }

    #[test]
    fn utf8_is_text() {
        assert!(is_text("héllo\nビル\n".as_bytes()));
    }

    #[test]
    fn nul_byte_is_not_text() {
        assert!(!is_text(b"hello\0world"));
    }

    #[test]
    fn nul_far_past_an_8_kib_sniff_window_is_still_not_text() {
        let mut v = vec![b'a'; 8 * 1024 + 1];
        *v.last_mut().unwrap() = 0;
        assert!(!is_text(&v));
    }

    #[test]
    fn nul_free_non_utf8_is_not_text() {
        assert!(!is_text(&[b'c', b'a', b'f', 0xE9, b'\n']));
    }
}
