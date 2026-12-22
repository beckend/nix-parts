//! The generic value tree every format parses into, plus deep equality.
//!
//! `Raw` carries a numeric/datetime token whose exact text must survive a
//! round-trip (TOML datetimes, YAML reals) — it emits verbatim and compares
//! by its text.

pub mod json;
pub mod toml;
pub mod yaml;

use std::collections::BTreeMap;

/// A format-neutral config value.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
  /// A string.
  Str(String),
  /// An integer.
  Int(i64),
  /// A float.
  Float(f64),
  /// A boolean.
  Bool(bool),
  /// A verbatim token (TOML datetime, YAML real) emitted as-is.
  Raw(String),
  /// An array.
  Array(Vec<Val>),
  /// A table; the BTreeMap makes the key order sorted.
  Table(BTreeMap<String, Val>),
}

impl Val {
  /// The recursion-friendly table view, when this value is a table.
  #[must_use]
  pub fn as_table(&self) -> Option<&BTreeMap<String, Val>> {
    match self {
      | Val::Table(t) => Some(t),
      _ => None,
    }
  }
}

#[cfg(test)]
mod testing;
