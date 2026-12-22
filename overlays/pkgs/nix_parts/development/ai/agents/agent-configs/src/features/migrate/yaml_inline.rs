//! A deterministic YAML emitter for the two documents the dsh migration
//! generates: the Cordis patch list (`cordis.patch.yml`) and the credentials
//! store (`.credentials.yaml`).
//!
//! A port of the deno `yaml_writer.ts`, kept behaviour-compatible with it: the
//! same scalars are quoted, the same documents come out, and the output is
//! byte-for-byte stable across runs and across Deno versions — the reason the
//! deno tool carries its own emitter instead of delegating to `@std/yaml`.
//!
//! Only the node kinds these documents use are modelled: scalars, string-keyed
//! mappings, block sequences, and scalar-only flow sequences. A mapping value
//! that is an empty mapping or an empty sequence is still emitted (`key: {}`),
//! because YAML would otherwise drop it.

use std::fmt;

/// Every scalar an emitted document can carry. `Null` renders as an empty
/// value.
#[derive(Clone, Debug, PartialEq)]
pub enum Scalar {
  /// A string.
  Text(String),
  /// A number, kept as the text it renders as.
  Number(String),
  /// A boolean.
  Bool(bool),
  /// YAML's empty value.
  Null,
}

/// One emitted YAML node: a scalar, a mapping, a sequence, or a flow sequence.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
  /// A scalar.
  Scalar(Scalar),
  /// A mapping; the entry order is the emission order.
  Map(Vec<(String, Node)>),
  /// A block sequence.
  Seq(Vec<Node>),
  /// A scalar-only list rendered inline (`[text, image]`).
  Flow(Vec<String>),
}

/// The failure an emitter reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YamlError {
  message: String,
}

impl YamlError {
  fn new(message: &str) -> Self {
    Self {
      message: message.to_string(),
    }
  }
}

impl fmt::Display for YamlError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.message)
  }
}

impl std::error::Error for YamlError {}

/// A scalar node. `Scalar::Null` is YAML's empty value (`key:`).
#[must_use]
pub fn scalar(value: Scalar) -> Node {
  Node::Scalar(value)
}

/// A mapping node; the entry order is the emission order, so it is the display
/// order.
#[must_use]
pub fn mapping(entries: Vec<(String, Node)>) -> Node {
  Node::Map(entries)
}

/// A block sequence node.
#[must_use]
pub fn sequence(items: Vec<Node>) -> Node {
  Node::Seq(items)
}

/// A scalar-only list rendered inline: `[text, image]`, the spelling dsh's
/// documentation uses.
#[must_use]
pub fn flow_sequence(values: Vec<String>) -> Node {
  Node::Flow(values)
}

/// Strings that YAML would read back as something other than this string:
/// booleans, `null`/tilde, and anything numeric. A plain rendering of one of
/// these silently changes the value's type, so they are quoted.
fn is_reserved_plain(text: &str) -> bool {
  let lower = text.to_ascii_lowercase();
  if matches!(
    lower.as_str(),
    "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~"
  ) {
    return true;
  }
  is_numeric_literal(&lower)
}

/// Whether the text is a number literal: `[-+]?digits[.digits][e[+-]digits]`.
fn is_numeric_literal(text: &str) -> bool {
  let bytes = text.as_bytes();
  let mut index = 0;
  if matches!(bytes.first(), Some(b'-' | b'+')) {
    index += 1;
  }
  let digits = index;
  while bytes.get(index).is_some_and(u8::is_ascii_digit) {
    index += 1;
  }
  if index == digits {
    return false;
  }
  if bytes.get(index) == Some(&b'.') {
    index += 1;
    let fraction = index;
    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
      index += 1;
    }
    if index == fraction {
      return false;
    }
  }
  if matches!(bytes.get(index), Some(b'e' | b'E')) {
    index += 1;
    if matches!(bytes.get(index), Some(b'-' | b'+')) {
      index += 1;
    }
    let exponent = index;
    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
      index += 1;
    }
    if index == exponent {
      return false;
    }
  }
  index == bytes.len()
}

/// Whether a string needs neither quoting nor an escape to survive a round
/// trip.
fn is_plain_safe(text: &str) -> bool {
  let mut chars = text.chars();
  let Some(first) = chars.next() else {
    return false;
  };
  if !(first.is_ascii_alphanumeric() || first == '_') {
    return false;
  }
  chars.all(|ch| {
    ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '+' | ':' | '@' | '/' | '-')
  })
}

/// Render one scalar. Strings that are plain-safe and not reserved render
/// bare; everything else renders single-quoted with `'` doubled, which is
/// YAML's own escape and never needs a backslash. A newline would not survive
/// that, so it is rejected rather than silently folded onto the next line.
///
/// # Errors
/// Fails when the scalar is a string carrying a newline.
pub fn emit_scalar(value: &Scalar) -> Result<String, YamlError> {
  match value {
    | Scalar::Null => Ok(String::new()),
    | Scalar::Number(text) => Ok(text.clone()),
    | Scalar::Bool(true) => Ok("true".to_string()),
    | Scalar::Bool(false) => Ok("false".to_string()),
    | Scalar::Text(text) => {
      if text.contains('\n') {
        return Err(YamlError::new("a YAML scalar cannot carry a newline"));
      }
      // Both tests run for every string: a plain-safe string is never
      // reserved, but a reserved one is not always plain-safe either.
      let plain_safe = is_plain_safe(text);
      let reserved = is_reserved_plain(text);
      if plain_safe && !reserved {
        return Ok(text.clone());
      }
      Ok(format!("'{}'", text.replace('\'', "''")))
    }
  }
}

/// The inline spelling of a flow sequence: `[a, b]`.
fn flow_text(values: &[String]) -> Result<String, YamlError> {
  let mut rendered = Vec::with_capacity(values.len());
  for value in values {
    rendered.push(emit_scalar(&Scalar::Text(value.clone()))?);
  }
  Ok(format!("[{}]", rendered.join(", ")))
}

/// The lines of one node rendered at `indent` columns, without a trailing
/// newline.
///
/// # Errors
/// Fails when a scalar in the node cannot be represented.
fn block(node: &Node, indent: usize) -> Result<Vec<String>, YamlError> {
  let pad = " ".repeat(indent);
  match node {
    | Node::Scalar(value) => Ok(vec![format!("{pad}{}", emit_scalar(value)?)]),
    | Node::Flow(values) => Ok(vec![format!("{pad}{}", flow_text(values)?)]),
    | Node::Map(entries) => {
      if entries.is_empty() {
        return Ok(vec![format!("{pad}{{}}")]);
      }
      let mut lines = Vec::new();
      for (key, value) in entries {
        let prefix = format!("{pad}{}:", emit_scalar(&Scalar::Text(key.clone()))?);
        match value {
          | Node::Map(inner) if inner.is_empty() => lines.push(format!("{prefix} {{}}")),
          | Node::Seq(inner) if inner.is_empty() => lines.push(format!("{prefix} []")),
          // A scalar and a flow sequence are one short line beside their key,
          // which is how dsh's own documentation writes `input: [text, image]`.
          | Node::Scalar(_) | Node::Flow(_) => {
            let mut rendered = block(value, 0)?;
            let line = rendered.remove(0);
            lines.push(format!("{prefix} {line}").trim_end().to_string());
          }
          | nested => {
            lines.push(prefix);
            lines.extend(block(nested, indent + 2)?);
          }
        }
      }
      Ok(lines)
    }
    | Node::Seq(items) => {
      if items.is_empty() {
        return Ok(vec![format!("{pad}[]")]);
      }
      let mut lines = Vec::new();
      for item in items {
        let prefix = format!("{pad}-");
        match item {
          | Node::Scalar(_) => {
            let mut rendered = block(item, 0)?;
            let line = rendered.remove(0);
            lines.push(format!("{prefix} {line}").trim_end().to_string());
          }
          | nested => {
            let mut rendered = block(nested, indent + 2)?;
            let head = rendered.remove(0);
            lines.push(format!("{prefix} {}", head.trim_start()));
            lines.extend(rendered);
          }
        }
      }
      Ok(lines)
    }
  }
}

/// Render a whole document: `header` comment lines, then the root node at
/// column zero, then a trailing newline.
///
/// # Errors
/// Fails when the root is a bare scalar (which would not be a valid Cordis
/// patch list) or when a scalar in it cannot be represented.
pub fn emit_document(root: &Node, header: &[String]) -> Result<String, YamlError> {
  if matches!(root, Node::Scalar(_)) {
    return Err(YamlError::new(
      "a YAML document root must be a mapping or a sequence",
    ));
  }
  let mut lines: Vec<String> = header
    .iter()
    .map(|line| {
      if line.is_empty() {
        "#".to_string()
      } else {
        format!("# {line}")
      }
    })
    .collect();
  lines.extend(block(root, 0)?);
  let mut document = lines.join("\n");
  document.push('\n');
  Ok(document)
}
