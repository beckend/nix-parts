//! YAML: parse via `yaml-rust2` (non-serde), emit block-style through a
//! deterministic writer, recursively key-sorted (the value tree is a
//! BTreeMap). Leading comment lines are preserved verbatim. Strings are
//! quoted whenever a plain rendering could re-parse as a bool, null,
//! number, or a different shape.

use super::Val;
use std::collections::BTreeMap;
use yaml_rust2::{Yaml, YamlLoader};

/// Parse the first YAML document into the value tree, keeping the leading
/// comment block.
///
/// # Errors
/// Fails with the yaml-rust2 message on malformed input.
pub fn parse(text: &str) -> Result<(Val, String), String> {
  let docs = YamlLoader::load_from_str(text).map_err(|e| e.to_string())?;
  let doc = docs.first().ok_or_else(|| "no YAML document".to_string())?;
  let val = yaml_to_val(doc)?;
  Ok((val, leading_comments(text)))
}

/// Emit the value tree as YAML, prepending the kept header. A sequence
/// root (a Cordis patch list) emits as top-level `- ` items.
#[must_use]
pub fn emit(v: &Val, header: &str) -> String {
  let mut out = String::new();
  if !header.is_empty() {
    out.push_str(header);
    if !header.ends_with('\n') {
      out.push('\n');
    }
  }
  match v {
    Val::Array(items) => {
      for item in items {
        out.push_str("- ");
        emit_item_body(&mut out, item, 0);
      }
    }
    Val::Table(t) => emit_map(&mut out, t, 0),
    scalar => {
      // scalar roots are legal YAML documents
      emit_scalar_val(&mut out, scalar);
      out.push('\n');
    }
  }
  out
}

fn leading_comments(text: &str) -> String {
  let mut keep = String::new();
  for line in text.lines() {
    let t = line.trim_start();
    if t.is_empty() || t.starts_with('#') {
      keep.push_str(line);
      keep.push('\n');
    } else {
      break;
    }
  }
  keep
}

fn yaml_to_val(y: &Yaml) -> Result<Val, String> {
  Ok(match y {
    Yaml::Real(r) => Val::Raw(r.clone()),
    Yaml::Integer(i) => Val::Int(*i),
    Yaml::String(s) => Val::Str(s.clone()),
    Yaml::Boolean(b) => Val::Bool(*b),
    Yaml::Array(a) => {
      let mut items = Vec::new();
      for x in a {
        items.push(yaml_to_val(x)?);
      }
      Val::Array(items)
    }
    Yaml::Hash(h) => {
      let mut map = BTreeMap::new();
      for (k, v) in h {
        let key = match k {
          Yaml::String(s) => s.clone(),
          Yaml::Integer(i) => i.to_string(),
          Yaml::Real(r) => r.clone(),
          other => format!("{other:?}"),
        };
        map.insert(key, yaml_to_val(v)?);
      }
      Val::Table(map)
    }
    Yaml::Null => Val::Str(String::new()),
    other => return Err(format!("unsupported YAML node: {other:?}")),
  })
}

fn is_plain_safe(s: &str) -> bool {
  if s.is_empty() {
    return false;
  }
  let lower = s.to_ascii_lowercase();
  if matches!(lower.as_str(), "true" | "false" | "null" | "~" | "yes" | "no" | "on" | "off") {
    return false;
  }
  if s.chars().next().is_some_and(|c| c == '-' || c.is_ascii_digit())
    && s.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | 'e' | 'E' | '+'))
  {
    return false;
  }
  s.chars().all(|c| {
    c.is_ascii_alphanumeric()
      || matches!(c, '_' | '-' | '.' | '/' | ' ' | '+' | ':' | '(' | ')' | '[' | ']' | ',')
  }) && !s.starts_with(['-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@', '`'])
    && !s.starts_with(' ')
    && !s.ends_with(' ')
    && !s.contains(": ")
    && !s.contains(" #")
}

fn emit_scalar(out: &mut String, s: &str) {
  if is_plain_safe(s) {
    out.push_str(s);
  } else {
    out.push('"');
    for ch in s.chars() {
      match ch {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\t' => out.push_str("\\t"),
        c if (c as u32) < 0x20 => out.push_str(&format!("\\x{:02x}", c as u32)),
        c => out.push(c),
      }
    }
    out.push('"');
  }
}

fn emit_scalar_val(out: &mut String, v: &Val) {
  match v {
    Val::Str(s) => emit_scalar(out, s),
    Val::Int(i) => out.push_str(&i.to_string()),
    Val::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
    Val::Raw(r) => out.push_str(r),
    Val::Float(f) => out.push_str(&f.to_string()),
    other => unreachable!("emit_scalar_val on non-scalar: {other:?}"),
  }
}

#[cfg(all(feature = "tests_unit", test))]
pub(crate) mod __testing {
  //! Test access to the private scalar emitter whose defensive
  //! non-scalar guard cannot be reached through public parsing.

  pub(crate) fn emit_scalar_val(out: &mut String, v: &super::Val) {
    super::emit_scalar_val(out, v)
  }
}

fn emit_value_node(out: &mut String, v: &Val, depth: usize) {
  match v {
    Val::Table(t) if t.is_empty() => {
      out.push_str(" {}\n");
    }
    Val::Array(items) if items.is_empty() => {
      out.push_str(" []\n");
    }
    Val::Table(t) => {
      out.push('\n');
      emit_map(out, t, depth + 1);
    }
    Val::Array(items) => {
      out.push('\n');
      for item in items {
        out.push_str(&"  ".repeat(depth + 1));
        out.push_str("- ");
        emit_item_body(out, item, depth + 1);
      }
    }
    scalar => {
      out.push(' ');
      emit_scalar_val(out, scalar);
      out.push('\n');
    }
  }
}

fn emit_map(out: &mut String, t: &BTreeMap<String, Val>, depth: usize) {
  if t.is_empty() {
    out.push_str("{}\n");
    return;
  }
  let ind = "  ".repeat(depth);
  for (k, v) in t {
    out.push_str(&ind);
    emit_scalar(out, k);
    out.push(':');
    emit_value_node(out, v, depth);
  }
}

fn emit_item_body(out: &mut String, v: &Val, depth: usize) {
  match v {
    Val::Table(t) => {
      if t.is_empty() {
        out.push_str("{}\n");
        return;
      }
      let mut first = true;
      for (k, val) in t {
        if !first {
          out.push_str(&"  ".repeat(depth + 1));
        }
        first = false;
        emit_scalar(out, k);
        out.push(':');
        emit_value_node(out, val, depth + 1);
      }
    }
    Val::Array(items) => {
      if items.is_empty() {
        out.push_str("[]\n");
        return;
      }
      out.push('\n');
      for item in items {
        out.push_str(&"  ".repeat(depth + 1));
        out.push_str("- ");
        emit_item_body(out, item, depth + 1);
      }
    }
    scalar => {
      out.push(' ');
      emit_scalar_val(out, scalar);
      out.push('\n');
    }
  }
}
