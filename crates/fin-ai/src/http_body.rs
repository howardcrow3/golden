//! Reading an HTTP response body with a size limit, so a broken or hostile server cannot make
//! the app hold an unbounded reply in memory. Used by the desktop app's HTTPS transports.
use std::io::Read;

/// The largest Turtle AI cloud reply read, in bytes.
pub const MAX_AI_REPLY: u64 = 1_000_000;
/// The largest bank sync service reply read, in bytes.
pub const MAX_BANK_REPLY: u64 = 5_000_000;

/// Read `body` as text, refusing it when the server says (`content_length`) or sends more than
/// `cap` bytes. It never reads more than `cap + 1` bytes.
pub fn read_capped(
    body: impl Read,
    content_length: Option<u64>,
    cap: u64,
) -> Result<String, String> {
    let too_big = || format!("the reply was larger than {} KB", cap / 1000);
    if content_length.is_some_and(|n| n > cap) {
        return Err(too_big());
    }
    let mut buf = Vec::new();
    body.take(cap + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > cap {
        return Err(too_big());
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A body that never ends, counting what was read from it.
    struct Endless<'a>(&'a mut u64);
    impl Read for Endless<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            buf.fill(b'x');
            *self.0 += buf.len() as u64;
            Ok(buf.len())
        }
    }

    #[test]
    fn a_reply_within_the_limit_is_read() {
        assert_eq!(
            read_capped(&b"{\"ok\":true}"[..], Some(11), 100).unwrap(),
            "{\"ok\":true}"
        );
        assert_eq!(read_capped(&b"abc"[..], None, 3).unwrap(), "abc");
    }

    #[test]
    fn a_declared_size_over_the_limit_is_refused_unread() {
        let mut read = 0;
        assert!(read_capped(Endless(&mut read), Some(2_000), 1_000).is_err());
        assert_eq!(read, 0);
    }

    #[test]
    fn an_endless_body_is_cut_off_at_the_limit() {
        let mut read = 0;
        let err = read_capped(Endless(&mut read), None, 1_000).unwrap_err();
        assert!(err.contains("larger than 1 KB"), "{err}");
        assert!(read <= 1_000 + 8192, "read {read} bytes");
        // A server that understates its size is cut off the same way.
        let mut read = 0;
        assert!(read_capped(Endless(&mut read), Some(10), 1_000).is_err());
    }
}
