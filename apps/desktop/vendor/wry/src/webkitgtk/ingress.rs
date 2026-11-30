// Copyright 2026 CZ-University contributors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::io::{ErrorKind, Read};

// The largest cz-app operation accepts 25 MiB of serialized payload. Leave
// 1 MiB for its command envelope. Never trust Content-Length for enforcement.
pub(super) const MAX_BODY_BYTES: usize = 26 * 1024 * 1024;
pub(super) const MAX_JSON_PUNCTUATION: usize = 262_144;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum BodyError {
  TooLarge,
  ReadFailed,
  Invalid,
}

/// Bound the allocated body before handing it to Tauri, including streams that
/// return short reads, provide no length, or fail after a valid JSON prefix.
pub(super) fn read_body(mut stream: impl Read, limit: usize) -> Result<Vec<u8>, BodyError> {
  let mut body = Vec::new();
  let mut chunk = [0u8; 8192];
  loop {
    let remaining = limit - body.len();
    let requested = chunk.len().min(remaining.saturating_add(1));
    let count = match stream.read(&mut chunk[..requested]) {
      Ok(0) => return Ok(body),
      Ok(n) if n <= remaining => n,
      Ok(_) => return Err(BodyError::TooLarge),
      Err(e) if e.kind() == ErrorKind::Interrupted => continue,
      Err(_) => return Err(BodyError::ReadFailed),
    };
    let needed = body.len() + count;
    if needed > body.capacity() {
      let target = needed.max(body.capacity().saturating_mul(2)).min(limit);
      body
        .try_reserve_exact(target - body.len())
        .map_err(|_| BodyError::ReadFailed)?;
    }
    body.extend_from_slice(&chunk[..count]);
  }
}

/// Limit array/object fanout before serde constructs its Value tree. Count
/// separators outside strings, leaving text, escapes and attachment content to
/// the byte cap. The actual parser remains responsible for JSON validity/depth.
pub(super) fn check_json_shape(body: &[u8], limit: usize) -> Result<(), BodyError> {
  let mut punctuation = 0;
  let mut quoted = false;
  let mut escaped = false;
  for &byte in body {
    if quoted {
      if escaped {
        escaped = false;
      } else if byte == b'\\' {
        escaped = true;
      } else if byte == b'"' {
        quoted = false;
      }
    } else if byte == b'"' {
      quoted = true;
    } else if matches!(byte, b'[' | b']' | b'{' | b'}' | b':' | b',') {
      punctuation += 1;
      if punctuation > limit {
        return Err(BodyError::TooLarge);
      }
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::io::{self, Cursor};

  struct ShortReads<'a>(&'a [u8]);
  impl Read for ShortReads<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
      self.0.read(&mut buf[..1])
    }
  }

  #[test]
  fn reads_until_eof_and_checks_one_byte_beyond_the_actual_limit() {
    assert_eq!(read_body(ShortReads(b"1234"), 4).unwrap(), b"1234");
    assert_eq!(read_body(ShortReads(b"12345"), 4), Err(BodyError::TooLarge));
    assert_eq!(read_body(&b""[..], 0).unwrap(), b"");
    assert_eq!(read_body(&b"x"[..], 0), Err(BodyError::TooLarge));
    let mut stream = Cursor::new(b"0123456789");
    assert_eq!(read_body(&mut stream, 3), Err(BodyError::TooLarge));
    assert_eq!(stream.position(), 4);
  }

  #[test]
  fn error_after_valid_prefix_never_dispatches_the_prefix() {
    struct Broken;
    impl Read for Broken {
      fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("fixture"))
      }
    }
    assert_eq!(
      read_body(b"{}".as_slice().chain(Broken), 4),
      Err(BodyError::ReadFailed)
    );
  }

  #[test]
  fn dense_structure_is_bounded_but_separators_in_strings_remain_data() {
    assert!(check_json_shape(br#"{"a":"[,]{}:\",,\\"}"#, 3).is_ok());
    assert!(check_json_shape(b"[0,1,2]", 4).is_ok());
    assert_eq!(check_json_shape(b"[0,1,2]", 3), Err(BodyError::TooLarge));
    assert_eq!(
      check_json_shape(br#"["\\\\",[]]"#, 4),
      Err(BodyError::TooLarge)
    );
  }
}
