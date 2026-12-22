//! TOML: parse via `toml_edit` (non-serde, the crate `toml` itself uses),
//! emit through a deterministic writer that lays simple keys first and
//! tables after — recursively key-sorted by construction (the value tree is
//! a BTreeMap). Leading comment lines are preserved verbatim.

use super::Val;
use std::collections::BTreeMap;
use toml_edit::{DocumentMut, Item, Table, Value};

/// Parse a TOML document into the value tree, keeping the leading comment
/// block (every line from the top until the first non-comment non-blank).
///
/// # Errors
/// Fails with the toml_edit message on malformed input.
pub fn parse(text: &str) -> Result<(Val, String), String> {
  let text = strip_redundant_table_headers(text);
  let doc = text.parse::<DocumentMut>().map_err(|e| e.to_string())?;
  let val = table_to_val(doc.as_table());
  Ok((val, leading_comments(&text)))
}

/// Emit the value tree as a TOML document, prepending the kept header.
#[must_use]
pub fn emit(v: &Val, header: &str) -> String {
  let mut out = String::new();
  if !header.is_empty() {
    out.push_str(header);
    if !header.ends_with('\n') {
      out.push('\n');
    }
  }
  emit_table(&mut out, &[], table_of(v));
  // Blank-line normalization: collapse every run of blank lines to a
  // single one and drop leading blanks. Without this the separator
  // placement drifts one blank per pass and `sort` never converges.
  let mut norm = String::with_capacity(out.len());
  let mut blank = true; // leading blanks are dropped
  for line in out.lines() {
    if line.trim().is_empty() {
      if !blank {
        norm.push('\n');
      }
      blank = true;
    } else {
      norm.push_str(line);
      norm.push('\n');
      blank = false;
    }
  }
  norm
}

fn table_of(v: &Val) -> &BTreeMap<String, Val> {
  // a TOML document root is a table by grammar
  v.as_table().expect("toml: root is not a table")
}

fn leading_comments(text: &str) -> String {
  let mut keep = String::new();
  for line in text.lines() {
    let t = line.trim_start();
    if t.starts_with('#') {
      keep.push_str(line);
      keep.push('\n');
    } else if !t.is_empty() {
      break;
    }
  }
  keep
}


/// The maki generator emits a bare `[table]` header immediately after its
/// own `[[table]]` header (a duplicate-key violation in strict TOML that
/// maki's loader tolerates). Drop the redundant line so a conformant parser
/// accepts the document; the re-emitted output is conformant TOML without
/// it, and the parsed value tree is unchanged.
fn strip_redundant_table_headers(text: &str) -> String {
  let mut out = Vec::new();
  let mut last_array_header: Option<String> = None;
  for line in text.lines() {
    let t = line.trim_start();
    if let Some(inner) = t.strip_prefix("[[").and_then(|r| r.strip_suffix("]]")) {
      last_array_header = Some(inner.trim().to_string());
      out.push(line);
    } else if t.starts_with('[') && t.ends_with(']') {
      let inner = t[1..t.len() - 1].trim();
      if last_array_header.as_deref() == Some(inner) {
        continue; // the redundant duplicate — skip it
      }
      last_array_header = None;
      out.push(line);
    } else {
      if !t.is_empty() {
        last_array_header = None;
      }
      out.push(line);
    }
  }
  out.join("\n")
}

fn table_to_val(t: &Table) -> Val {
  Val::Table(
    t.iter()
      .map(|(k, item)| (k.to_string(), item_to_val(item)))
      .collect(),
  )
}

fn item_to_val(item: &Item) -> Val {
  match item {
    Item::Table(t) => table_to_val(t),
    Item::ArrayOfTables(a) => Val::Array(a.iter().map(table_to_val).collect()),
    Item::Value(v) => value_to_val(v),
    Item::None => Val::Table(BTreeMap::new()),
  }
}

fn value_to_val(v: &Value) -> Val {
  match v {
    Value::String(s) => Val::Str(s.value().to_string()),
    Value::Integer(i) => Val::Int(*i.value()),
    Value::Float(f) => Val::Float(*f.value()),
    Value::Boolean(b) => Val::Bool(*b.value()),
    Value::Datetime(d) => Val::Raw(d.value().to_string()),
    Value::Array(a) => Val::Array(a.iter().map(value_to_val).collect()),
    Value::InlineTable(t) => Val::Table(
      t.iter()
        .map(|(k, iv)| (k.to_string(), value_to_val(iv)))
        .collect(),
    ),
  }
}

fn emit_inline(v: &Val) -> String {
  match v {
    Val::Str(s) => quote_str(s),
    Val::Int(i) => i.to_string(),
    Val::Float(f) => fmt_float(*f),
    Val::Bool(b) => b.to_string(),
    Val::Raw(r) => r.clone(),
    Val::Array(items) => {
      let inner = items.iter().map(emit_inline).collect::<Vec<_>>().join(", ");
      format!("[{inner}]")
    }
    Val::Table(t) => {
      let inner = t
        .iter()
        .map(|(k, val)| format!("{} = {}", quote_key(k), emit_inline(val)))
        .collect::<Vec<_>>()
        .join(", ");
      format!("{{ {inner} }}")
    }
  }
}

fn fmt_float(f: f64) -> String {
  let s = f.to_string();
  if s.contains('.') || s.contains('e') || s.contains('E') {
    s
  } else {
    format!("{s}.0")
  }
}

fn quote_key(k: &str) -> String {
  if !k.is_empty()
    && k.chars()
      .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
  {
    k.to_string()
  } else {
    quote_str(k)
  }
}

fn quote_str(s: &str) -> String {
  let mut out = String::with_capacity(s.len() + 2);
  out.push('"');
  for ch in s.chars() {
    match ch {
      '"' => out.push_str("\\\""),
      '\\' => out.push_str("\\\\"),
      '\n' => out.push_str("\\n"),
      '\t' => out.push_str("\\t"),
      '\r' => out.push_str("\\r"),
      c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
      c => out.push(c),
    }
  }
  out.push('"');
  out
}

fn header(path: &[String], array: bool) -> String {
  let inner = path
    .iter()
    .map(|p| quote_key(p))
    .collect::<Vec<_>>()
    .join(".");
  if array {
    format!("[[{inner}]]")
  } else {
    format!("[{inner}]")
  }
}

fn emit_table(out: &mut String, path: &[String], t: &BTreeMap<String, Val>) {
  emit_table_inner(out, path, t, false);
}

/// `aot_element`: this call renders an element of an array-of-tables whose
/// `[[path]]` header the caller already wrote — suppress the `[path]`
/// header here (a second header is a strict-TOML duplicate-key error).
fn emit_table_inner(
  out: &mut String,
  path: &[String],
  t: &BTreeMap<String, Val>,
  aot_element: bool,
) {
  let mut plain = Vec::new();
  let mut sub_tables = Vec::new();
  let mut sub_arrays = Vec::new();
  for (k, v) in t {
    match v {
      Val::Table(sub) => sub_tables.push((k.clone(), sub)),
      Val::Array(items) if !items.is_empty() && items.iter().all(|v| matches!(v, Val::Table(_))) => {
        // keep the classified tables only — every element is a table here
        sub_arrays.push((
          k.clone(),
          items.iter().filter_map(Val::as_table).collect::<Vec<_>>(),
        ));
      }
      v => plain.push((k.clone(), v)),
    }
  }

  // A blank separator goes before every table header; the document is
  // blank-normalized at the end of emit, which makes repeated sorts
  // idempotent (single blank lines everywhere).
  if !aot_element
    && !path.is_empty()
    && (!plain.is_empty() || (sub_tables.is_empty() && sub_arrays.is_empty()))
  {
    out.push('\n');
    out.push_str(&header(path, false));
    out.push('\n');
  }
  for (k, v) in &plain {
    out.push_str(&format!("{} = {}\n", quote_key(k), emit_inline(v)));
  }
  for (k, sub) in &sub_tables {
    let mut child = path.to_vec();
    child.push(k.clone());
    emit_table(out, &child, sub);
  }
  for (k, tables) in &sub_arrays {
    let mut child = path.to_vec();
    child.push(k.clone());
    for sub in tables {
      out.push('\n');
      out.push_str(&header(&child, true));
      out.push('\n');
      emit_table_inner(out, &child, sub, true);
    }
  }
}

#[cfg(all(feature = "tests_unit", test))]
pub(crate) mod __testing {
  //! Test access to the private item mapper whose `Item::None` arm cannot
  //! be reached through public parsing (iterating a parsed document never
  //! yields absent items).

  use super::{Item, Val};

  pub(crate) fn item_to_val(item: &Item) -> Val {
    super::item_to_val(item)
  }
}
