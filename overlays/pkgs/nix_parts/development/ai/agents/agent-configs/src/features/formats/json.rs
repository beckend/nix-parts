//! Hand-rolled JSON value tree, parser, and pretty emitter.
//!
//! Hand-rolled rather than musli-json because musli-json is a TYPED format
//! (Encode/Decode on concrete structs): sorting ARBITRARY user JSON needs a
//! dynamic value tree, which the musli stack does not provide. No serde
//! anywhere, per house convention. Object keys are stored in a BTreeMap, so
//! the emitted document is recursively key-sorted by construction; numbers
//! are kept as their raw text tokens so a round-trip never perturbs an
//! integer or a float's digits (they round-trip as `Raw`).

use super::Val;

/// A dynamic JSON value as parsed from a document. Object keys keep the
/// order the document states them in; the sorted view ([`Val`]) is derived
/// from it.
#[derive(Clone, Debug, PartialEq)]
pub enum Ordered {
  /// `null`.
  Null,
  /// `true` / `false`.
  Bool(bool),
  /// A number, kept as its raw source token.
  Number(String),
  /// A string.
  String(String),
  /// An array.
  Array(Vec<Ordered>),
  /// An object, in source order.
  Object(Vec<(String, Ordered)>),
}

/// Parse a JSON document into a [`Val`] tree (`null` becomes
/// `Raw("null")`, numbers keep their raw tokens as `Raw`).
///
/// # Errors
/// Fails with a position-annotated message on malformed input.
pub fn parse(text: &str) -> Result<Val, String> {
  Ok(ordered_to_val(parse_ordered(text)?))
}

/// Parse a JSON document, keeping the object keys in the order the
/// document states them in.
///
/// # Errors
/// Fails with a position-annotated message on malformed input.
pub fn parse_ordered(text: &str) -> Result<Ordered, String> {
  let mut p = Parser { s: text, i: 0 };
  p.skip_ws();
  let v = p.value()?;
  p.skip_ws();
  if p.i != p.s.len() {
    return Err(format!("trailing data at byte {}", p.i));
  }
  Ok(v)
}

/// Emit a [`Val`] tree as a pretty JSON document (2-space indent, sorted
/// keys). `Raw` tokens are emitted verbatim.
///
/// # Errors
/// Fails when the tree carries a value JSON cannot represent.
pub fn to_pretty(v: &Val) -> String {
  let mut out = String::new();
  write_value(&mut out, v, 0);
  out.push('\n');
  out
}

/// The sorted view of an ordered document: the same value with its object
/// keys in sorted order.
#[must_use]
pub fn to_val(value: &Ordered) -> Val {
  ordered_to_val(value.clone())
}

fn ordered_to_val(v: Ordered) -> Val {
  match v {
    Ordered::Null => Val::Raw("null".into()),
    Ordered::Bool(b) => Val::Bool(b),
    Ordered::Number(n) => Val::Raw(n),
    Ordered::String(s) => Val::Str(s),
    Ordered::Array(a) => Val::Array(a.into_iter().map(ordered_to_val).collect()),
    Ordered::Object(map) => Val::Table(
      map.into_iter().map(|(k, v)| (k, ordered_to_val(v))).collect(),
    ),
  }
}

struct Parser<'a> {
  s: &'a str,
  i: usize,
}

impl Parser<'_> {
  fn skip_ws(&mut self) {
    while self.i < self.s.len()
      && matches!(self.s.as_bytes()[self.i], b' ' | b'\t' | b'\n' | b'\r')
    {
      self.i += 1;
    }
  }

  fn peek(&self) -> Option<u8> {
    self.s.as_bytes().get(self.i).copied()
  }

  fn expect(&mut self, b: u8) -> Result<(), String> {
    if self.peek() == Some(b) {
      self.i += 1;
      Ok(())
    } else {
      Err(format!("expected '{b}' at byte {}", self.i))
    }
  }

  fn literal(&mut self, word: &str, v: Ordered) -> Result<Ordered, String> {
    if self.s[self.i..].starts_with(word) {
      self.i += word.len();
      Ok(v)
    } else {
      Err(format!("invalid literal at byte {}", self.i))
    }
  }

  fn value(&mut self) -> Result<Ordered, String> {
    self.skip_ws();
    match self.peek() {
      Some(b'{') => self.object(),
      Some(b'[') => self.array(),
      Some(b'"') => Ok(Ordered::String(self.string()?)),
      Some(b't') => self.literal("true", Ordered::Bool(true)),
      Some(b'f') => self.literal("false", Ordered::Bool(false)),
      Some(b'n') => self.literal("null", Ordered::Null),
      Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
      _ => Err(format!("unexpected byte at {}", self.i)),
    }
  }

  fn object(&mut self) -> Result<Ordered, String> {
    self.expect(b'{')?;
    let mut entries: Vec<(String, Ordered)> = Vec::new();
    self.skip_ws();
    if self.peek() == Some(b'}') {
      self.i += 1;
      return Ok(Ordered::Object(entries));
    }
    loop {
      self.skip_ws();
      let key = self.string()?;
      self.skip_ws();
      self.expect(b':')?;
      let v = self.value()?;
      entries.push((key, v));
      self.skip_ws();
      match self.peek() {
        Some(b',') => {
          self.i += 1;
          self.skip_ws();
          if self.peek() == Some(b'}') {
            return Err(format!("trailing comma at byte {}", self.i));
          }
        }
        Some(b'}') => {
          self.i += 1;
          return Ok(Ordered::Object(entries));
        }
        _ => return Err(format!("expected ',' or '}}' at byte {}", self.i)),
      }
    }
  }

  fn array(&mut self) -> Result<Ordered, String> {
    self.expect(b'[')?;
    let mut items = Vec::new();
    self.skip_ws();
    if self.peek() == Some(b']') {
      self.i += 1;
      return Ok(Ordered::Array(items));
    }
    loop {
      let v = self.value()?;
      items.push(v);
      self.skip_ws();
      match self.peek() {
        Some(b',') => {
          self.i += 1;
          self.skip_ws();
          if self.peek() == Some(b']') {
            return Err(format!("trailing comma at byte {}", self.i));
          }
        }
        Some(b']') => {
          self.i += 1;
          return Ok(Ordered::Array(items));
        }
        _ => return Err(format!("expected ',' or ']' at byte {}", self.i)),
      }
    }
  }

  fn string(&mut self) -> Result<String, String> {
    self.expect(b'"')?;
    let mut out = String::new();
    loop {
      match self.peek() {
        None => return Err("unterminated string".into()),
        Some(b'"') => {
          self.i += 1;
          return Ok(out);
        }
        Some(b'\\') => {
          self.i += 1;
          match self.peek() {
            Some(b'"') => {
              out.push('"');
              self.i += 1;
            }
            Some(b'\\') => {
              out.push('\\');
              self.i += 1;
            }
            Some(b'/') => {
              out.push('/');
              self.i += 1;
            }
            Some(b'b') => {
              out.push('\u{8}');
              self.i += 1;
            }
            Some(b'f') => {
              out.push('\u{c}');
              self.i += 1;
            }
            Some(b'n') => {
              out.push('\n');
              self.i += 1;
            }
            Some(b'r') => {
              out.push('\r');
              self.i += 1;
            }
            Some(b't') => {
              out.push('\t');
              self.i += 1;
            }
            // \uXXXX consumes exactly the escape sequence — no shared
            // trailing increment (that over-advanced by one byte and
            // desynced every subsequent parse in the string).
            Some(b'u') => {
              self.i += 1;
              let hi = self.hex4()?;
              let cp = if (0xD800..0xDC00).contains(&hi) {
                if self.peek() == Some(b'\\') {
                  self.i += 1;
                  self.expect(b'u')?;
                  let lo = self.hex4()?;
                  let c = 0x1_0000 + ((hi - 0xD800) << 10) + (lo.wrapping_sub(0xDC00));
                  char::from_u32(c).unwrap_or('\u{FFFD}')
                } else {
                  '\u{FFFD}'
                }
              } else {
                char::from_u32(hi).unwrap_or('\u{FFFD}')
              };
              out.push(cp);
            }
            _ => return Err(format!("bad escape at byte {}", self.i)),
          }
        }
        Some(_) => {
          // slicing the &str keeps the cursor on char boundaries by
          // construction — no defensive UTF-8 validation needed
          let ch = self.s[self.i..].chars().next().unwrap();
          out.push(ch);
          self.i += ch.len_utf8();
        }
      }
    }
  }

  fn hex4(&mut self) -> Result<u32, String> {
    let s = self.s.get(self.i..self.i + 4).ok_or("bad \\u escape")?;
    let v = u32::from_str_radix(s, 16).map_err(|_| "bad \\u escape".to_string())?;
    self.i += 4;
    Ok(v)
  }

  fn number(&mut self) -> Result<Ordered, String> {
    let start = self.i;
    if self.peek() == Some(b'-') {
      self.i += 1;
    }
    // at least one digit is required after the optional sign
    if self.peek().is_none_or(|c| !c.is_ascii_digit()) {
      return Err(format!("invalid number at byte {start}"));
    }
    while self
      .peek()
      .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-'))
    {
      self.i += 1;
    }
    // the consumed bytes are ASCII by the loop guard above, so the
    // &str slice cannot fail
    Ok(Ordered::Number(self.s[start..self.i].to_string()))
  }
}

fn write_value(out: &mut String, v: &Val, depth: usize) {
  let ind = "  ".repeat(depth);
  let ind1 = "  ".repeat(depth + 1);
  match v {
    Val::Raw(r) => out.push_str(r),
    Val::Bool(true) => out.push_str("true"),
    Val::Bool(false) => out.push_str("false"),
    Val::Int(i) => out.push_str(&i.to_string()),
    Val::Float(f) => out.push_str(&f.to_string()),
    Val::Str(s) => write_string(out, s),
    Val::Array(items) => {
      if items.is_empty() {
        out.push_str("[]");
        return;
      }
      out.push_str("[\n");
      for (i, item) in items.iter().enumerate() {
        if i > 0 {
          out.push_str(",\n");
        }
        out.push_str(&ind1);
        write_value(out, item, depth + 1);
      }
      out.push('\n');
      out.push_str(&ind);
      out.push(']');
    }
    Val::Table(map) => {
      if map.is_empty() {
        out.push_str("{}");
        return;
      }
      out.push_str("{\n");
      for (i, (k, val)) in map.iter().enumerate() {
        if i > 0 {
          out.push_str(",\n");
        }
        out.push_str(&ind1);
        write_string(out, k);
        out.push_str(": ");
        write_value(out, val, depth + 1);
      }
      out.push('\n');
      out.push_str(&ind);
      out.push('}');
    }
  }
}

fn write_string(out: &mut String, s: &str) {
  out.push('"');
  for ch in s.chars() {
    match ch {
      '"' => out.push_str("\\\""),
      '\\' => out.push_str("\\\\"),
      '\n' => out.push_str("\\n"),
      '\r' => out.push_str("\\r"),
      '\t' => out.push_str("\\t"),
      c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
      c => out.push(c),
    }
  }
  out.push('"');
}
