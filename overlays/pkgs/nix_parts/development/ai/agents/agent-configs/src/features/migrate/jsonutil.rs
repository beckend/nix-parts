//! JSON helpers shared by the migrations: the plain-object view,
//! Python-style truthiness, camelCase → snake_case key renaming, and the
//! recursive key coercion of parsed opencode payloads.
//!
//! A port of the deno `json_utils.ts` helpers `renameCamel` and
//! `coerceJson`, kept behaviour-compatible with them.

use crate::features::formats::Val;
use std::collections::BTreeMap;

/// The plain-object view of a value, when it is an object.
#[must_use]
pub fn plain_dict(value: &Val) -> Option<&BTreeMap<String, Val>> {
  value.as_table()
}

/// Python-style truthiness: empty strings, zero, empty arrays and empty
/// objects are falsy — the semantics the deno tools inherited from the
/// Python scripts they replaced.
#[must_use]
pub fn is_truthy(value: &Val) -> bool {
  match value {
    | Val::Str(s) => !s.is_empty(),
    | Val::Int(i) => *i != 0,
    | Val::Float(f) => *f != 0.0,
    | Val::Bool(b) => *b,
    | Val::Raw(r) => r.parse::<f64>().is_ok_and(|f| f != 0.0),
    | Val::Array(items) => !items.is_empty(),
    | Val::Table(t) => !t.is_empty(),
  }
}

/// The string a value carries, when it is a string.
#[must_use]
pub fn as_str(value: &Val) -> Option<&str> {
  match value {
    | Val::Str(s) => Some(s.as_str()),
    _ => None,
  }
}

/// The boolean a value carries, when it is a boolean.
#[must_use]
pub fn as_bool(value: &Val) -> Option<bool> {
  match value {
    | Val::Bool(b) => Some(*b),
    _ => None,
  }
}

/// The number a value carries, when it is a number.
#[must_use]
pub fn as_number(value: &Val) -> Option<f64> {
  match value {
    | Val::Int(i) => Some(*i as f64),
    | Val::Float(f) => Some(*f),
    | Val::Raw(r) => r.parse::<f64>().ok(),
    _ => None,
  }
}

/// The integer a value carries, when it is a number with no fractional part
/// (the deno tools' `Number.isInteger` test).
#[must_use]
pub fn as_int(value: &Val) -> Option<i64> {
  match value {
    | Val::Int(i) => Some(*i),
    | Val::Float(f) if f.fract() == 0.0 => Some(*f as i64),
    | Val::Raw(r) => r
      .parse::<f64>()
      .ok()
      .filter(|f| f.fract() == 0.0)
      .map(|f| f as i64),
    _ => None,
  }
}

/// The camelCase key the openai-compatible wire format spells in snake_case.
/// opencode states the effort as `reasoningEffort`; the openai path expects
/// `reasoning_effort`.
#[must_use]
pub fn rename_camel(key: &str) -> &str {
  match key {
    "reasoningEffort" => "reasoning_effort",
    _ => key,
  }
}

/// Recursively normalize: object keys go through [`rename_camel`], leaves
/// pass through.
#[must_use]
pub fn coerce_json(value: &Val) -> Val {
  match value {
    | Val::Table(t) => Val::Table(
      t.iter()
        .map(|(k, v)| (rename_camel(k).to_string(), coerce_json(v)))
        .collect(),
    ),
    | Val::Array(items) => Val::Array(items.iter().map(coerce_json).collect()),
    | other => other.clone(),
  }
}

/// The members of an object, or an empty list when the value is not one.
#[must_use]
pub fn dict_entries(value: &Val) -> Vec<(&String, &Val)> {
  plain_dict(value).map(|t| t.iter().collect()).unwrap_or_default()
}

/// The member of an object under `key`, when the value is an object that
/// carries it.
#[must_use]
pub fn get<'a>(value: &'a Val, key: &str) -> Option<&'a Val> {
  plain_dict(value)?.get(key)
}
