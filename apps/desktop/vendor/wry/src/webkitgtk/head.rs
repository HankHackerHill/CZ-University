// Copyright 2026 CZ-University contributors
// SPDX-License-Identifier: Apache-2.0 OR MIT

pub(super) const MAX_URI_BYTES: usize = 8 * 1024;
pub(super) const MAX_METHOD_BYTES: usize = 32;

pub(super) const MAX_HEADER_NAME: usize = 256;
pub(super) const MAX_HEADER_VALUE: usize = 8192;

/// Borrow a C string without an unbounded strlen. Read at most limit+1 bytes.
///
/// # Safety
/// The pointer must be null or refer to an immutable, NUL-terminated C string
/// that remains live for the entire returned borrow. The caller supplies a small
/// constant limit. Bytes beyond the first terminator are never accessed.
pub(super) unsafe fn bounded_cstr<'a>(
  ptr: *const std::ffi::c_char,
  limit: usize,
) -> Option<&'a [u8]> {
  if ptr.is_null() {
    return None;
  }
  for length in 0..=limit {
    // SAFETY: previous bytes were nonzero; the C string includes a terminator.
    if unsafe { *ptr.add(length) } == 0 {
      // SAFETY: this prefix belongs to the same live string, by caller contract.
      return Some(unsafe { std::slice::from_raw_parts(ptr.cast(), length) });
    }
  }
  None
}

#[derive(Default)]
pub(super) struct HeaderBudget {
  count: usize,
  bytes: usize,
}

impl HeaderBudget {
  // Count repeated fields as well; do this before creating Rust header values.
  pub(super) fn charge(&mut self, name: usize, value: usize) -> bool {
    if name > MAX_HEADER_NAME
      || value > MAX_HEADER_VALUE
      || self.count == 64
      || self.bytes + (name + value) > 32768
    {
      return false;
    }
    self.count += 1;
    self.bytes += name + value;
    true
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn borrows_exactly_bounded_nul_terminated_input() {
    let s = c"abc";
    // SAFETY: this literal has static lifetime and includes its terminator.
    unsafe {
      assert_eq!(bounded_cstr(s.as_ptr(), 3), Some(b"abc".as_slice()));
      assert_eq!(bounded_cstr(s.as_ptr(), 2), None);
      assert_eq!(bounded_cstr(std::ptr::null(), 0), None);
    }
  }

  #[test]
  fn field_count_individual_and_aggregate_limits_are_independent() {
    let mut budget = HeaderBudget::default();
    assert!(!budget.charge(257, 0));
    assert!(!budget.charge(1, usize::MAX));
    for _ in 0..64 {
      assert!(budget.charge(1, 0));
    }
    assert!(!budget.charge(1, 0));
    let mut budget = HeaderBudget::default();
    for _ in 0..4 {
      assert!(budget.charge(1, 8191));
    }
    assert!(!budget.charge(1, 0));
    assert!(MAX_METHOD_BYTES >= "OPTIONS".len());
    assert!(MAX_URI_BYTES > "ipc://localhost/cz_command".len());
  }
}
