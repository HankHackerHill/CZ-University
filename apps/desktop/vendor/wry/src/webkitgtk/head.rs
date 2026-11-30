// Copyright 2026 CZ-University contributors
// SPDX-License-Identifier: Apache-2.0 OR MIT

pub(super) const MAX_URI_BYTES: usize = 8 * 1024;
pub(super) const MAX_METHOD_BYTES: usize = 32;

pub(super) const MAX_HEADER_NAME: usize = 256;
pub(super) const MAX_HEADER_VALUE: usize = 8192;

// Stop before examining a byte after the first terminator or beyond the limit.
pub(super) fn nul_within(limit: usize, mut byte_at: impl FnMut(usize) -> u8) -> Option<usize> {
  (0..=limit).find(|&i| byte_at(i) == 0)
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
  fn scans_only_through_the_limit_or_first_terminator() {
    let terminated = b"abc\0";
    assert_eq!(nul_within(3, |i| terminated[i]), Some(3));
    assert_eq!(nul_within(2, |i| terminated[i]), None);
    assert_eq!(nul_within(99, |i| terminated[i]), Some(3));
    assert_eq!(nul_within(0, |_| 0), Some(0));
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
