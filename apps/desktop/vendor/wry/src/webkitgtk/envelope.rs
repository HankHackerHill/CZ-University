// Copyright 2026 CZ-University contributors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::de::{self, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::fmt;

use super::ingress::BodyError;

pub(super) const ORDINARY_PAYLOAD_BYTES: usize = 1024 * 1024;
const MAX_META_BYTES: usize = 16 * 1024;
const MAX_OPERATION_BYTES: usize = 128;

/// Match Tauri 2.12.5's percent-decoded command path, including equivalent
/// encodings, without allocating a decoded path of attacker-selected length.
pub(super) fn is_app_command(path: &str) -> bool {
  let path = path.as_bytes();
  percent_encoding::percent_decode(path.strip_prefix(b"/").unwrap_or(path))
    .eq(b"cz_command".iter().copied())
}

// Keep the native raw-wire limits synchronized with cz-app's semantic limits.
// The desktop test compares every exceptional operation and the default.
pub(super) fn payload_limit(op: &str) -> usize {
  let mib = ORDINARY_PAYLOAD_BYTES;
  match op {
    "evidence.attach_file" => 23 * mib,
    "notes.create" | "notes.revise" | "assessment.submit" => 25 * mib,
    "curriculum.import" | "curriculum.validate" => 8 * mib,
    "curriculum.promote" => 16 * mib,
    _ => mib,
  }
}

struct Fields<'a> {
  op: &'a RawValue,
  meta: &'a RawValue,
  payload: &'a RawValue,
}

struct EnvelopeVisitor;

impl<'de> Visitor<'de> for EnvelopeVisitor {
  type Value = Fields<'de>;

  fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("a CZ command envelope")
  }

  fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
    let (mut op, mut meta, mut payload) = (None, None, None);
    while let Some(raw_key) = map.next_key::<&RawValue>()? {
      // A raw borrowed key is crucial. String deserialization first could
      // allocate scratch space for an entire escaped, untrusted field name.
      if raw_key.get().len() > 2 + 6 * "payload".len() {
        return Err(de::Error::custom("invalid command field name"));
      }
      let key = serde_json::from_str::<String>(raw_key.get())
        .map_err(|_| de::Error::custom("invalid command field name"))?;
      let slot = match key.as_str() {
        "op" => &mut op,
        "meta" => &mut meta,
        "payload" => &mut payload,
        _ => return Err(de::Error::custom("unknown command field")),
      };
      if slot.is_some() {
        return Err(de::Error::custom("duplicate command field"));
      }
      *slot = Some(map.next_value::<&RawValue>()?);
    }
    Ok(Fields {
      op: op.ok_or_else(|| de::Error::missing_field("op"))?,
      meta: meta.ok_or_else(|| de::Error::missing_field("meta"))?,
      payload: payload.ok_or_else(|| de::Error::missing_field("payload"))?,
    })
  }
}

pub(super) fn check_fields(body: &[u8]) -> Result<(), BodyError> {
  check_fields_with(body, payload_limit)
}

fn check_fields_with(body: &[u8], budget: impl FnOnce(&str) -> usize) -> Result<(), BodyError> {
  use serde::de::Deserializer;
  let mut de = serde_json::Deserializer::from_slice(body);
  let fields = de
    .deserialize_map(EnvelopeVisitor)
    .map_err(|_| BodyError::Invalid)?;
  de.end().map_err(|_| BodyError::Invalid)?;
  // Permit fully escaped valid operation names while bounding the temporary
  // decoded string before we choose a payload budget.
  if fields.op.get().len() > 2 + 6 * MAX_OPERATION_BYTES || fields.meta.get().len() > MAX_META_BYTES
  {
    return Err(BodyError::TooLarge);
  }
  let op: String = serde_json::from_str(fields.op.get()).map_err(|_| BodyError::Invalid)?;
  if op.len() > MAX_OPERATION_BYTES {
    return Err(BodyError::TooLarge);
  }
  if !fields.meta.get().starts_with('{') {
    return Err(BodyError::Invalid);
  }
  if fields.payload.get().len() > budget(&op) {
    return Err(BodyError::TooLarge);
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn names_match_tauris_decoded_path() {
    assert!(is_app_command("/cz_command"));
    assert!(is_app_command("/%63z_%63ommand"));
    assert!(!is_app_command("/cz_command/extra"));
  }

  #[test]
  fn accepts_escaped_keys_and_operation_and_any_field_order() {
    let envelope = br#"{"payload":{"data":"[},\""},"\u006deta":{},"\u006fp":"notes.\u0063reate"}"#;
    assert_eq!(check_fields(envelope), Ok(()));
  }

  #[test]
  fn rejects_extra_or_duplicate_keys_even_if_escaped_or_reordered() {
    for body in [
      r#"{"op":"a","meta":{},"payload":{},"\u006fp":"b"}"#,
      r#"{"\u006deta":{},"op":"a","meta":{},"payload":{}}"#,
      r#"{"op":"a","meta":{},"unknown":null,"payload":{}}"#,
      r#"{"op":"a","meta":{},"payload":{}} []"#,
      r#"{"op":"a","payload":{}}"#,
      r#"{"op":false,"meta":{},"payload":{}}"#,
      r#"{"op":"a","meta":null,"payload":{}}"#,
    ] {
      assert_eq!(check_fields(body.as_bytes()), Err(BodyError::Invalid));
    }
  }

  #[test]
  fn enforces_the_selected_raw_payload_budget_before_constructing_a_tree() {
    let body = br#"{"payload":[1,2],"meta":{},"op":"notes.\u0063reate"}"#;
    let check = |limit| {
      check_fields_with(body, |op| {
        assert_eq!(op, "notes.create");
        limit
      })
    };
    assert_eq!(check(5), Ok(()));
    assert_eq!(check(4), Err(BodyError::TooLarge));
  }

  #[test]
  fn enforces_separate_metadata_and_operation_limits() {
    let envelope = |op: &str, meta_value: &str| {
      format!(r#"{{"op":"{op}","meta":{{"m":"{meta_value}"}},"payload":{{}}}}"#)
    };
    let op = "a".repeat(MAX_OPERATION_BYTES);
    let meta = "x".repeat(MAX_META_BYTES - r#"{"m":""}"#.len());
    assert!(check_fields(envelope(&op, &meta).as_bytes()).is_ok());
    assert_eq!(
      check_fields(envelope(&format!("{op}a"), "").as_bytes()),
      Err(BodyError::TooLarge)
    );
    assert_eq!(
      check_fields(envelope("a", &format!("{meta}x")).as_bytes()),
      Err(BodyError::TooLarge)
    );
  }
}
