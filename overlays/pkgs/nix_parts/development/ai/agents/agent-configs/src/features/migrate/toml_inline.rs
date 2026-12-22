//! Minimal TOML emission for the generated provider documents: JSON quoting
//! and single-line inline values.
//!
//! A port of the deno `toml_writer.ts` helpers `quoteToml` and
//! `emitTomlInline`, byte-compatible with the Python `json.dumps` / `repr`
//! formatting the tool it replaces used.

use crate::features::formats::Val;

/// JSON-quote a string the way Python's `json.dumps` does with
/// `ensure_ascii=True`: escape `"`, `\` and control characters, and emit
/// every non-ASCII code point as `\uXXXX` (astral characters as an explicit
/// surrogate pair).
#[must_use]
pub fn quote_toml(value: &str) -> String {
  let mut out = String::with_capacity(value.len() + 2);
  out.push('"');
  for ch in value.chars() {
    match ch {
      '"' => out.push_str("\\\""),
      '\\' => out.push_str("\\\\"),
      '\u{8}' => out.push_str("\\b"),
      '\u{c}' => out.push_str("\\f"),
      '\n' => out.push_str("\\n"),
      '\r' => out.push_str("\\r"),
      '\t' => out.push_str("\\t"),
      c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
      c if (c as u32) < 0x7f => out.push(c),
      c => {
        let cp = c as u32;
        if cp <= 0xffff {
          out.push_str(&format!("\\u{:04x}", cp));
        } else {
          // an astral code point is two UTF-16 code units
          let v = cp - 0x1_0000;
          let hi = 0xd800 + (v >> 10);
          let lo = 0xdc00 + (v & 0x3ff);
          out.push_str(&format!("\\u{hi:04x}\\u{lo:04x}"));
        }
      }
    }
  }
  out.push('"');
  out
}

/// Render a finite float the way Python's `repr()` does: shortest
/// round-trip digits, integral floats keep a `.0` suffix, and exponential
/// notation is used outside `[1e-4, 1e16)` with a sign and at least two
/// exponent digits (`1e-05`, `1.5e+20`).
#[must_use]
pub fn repr_float(value: f64) -> String {
  let abs = value.abs();
  if value != 0.0 && (abs < 1e-4 || abs >= 1e16) {
    let sci = format!("{value:e}");
    // the exponent form always carries the separator
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let (sign, digits) = match exponent.strip_prefix('-') {
      | Some(rest) => ("-", rest),
      | None => ("+", exponent.trim_start_matches('+')),
    };
    return format!("{mantissa}e{sign}{digits:0>2}");
  }
  if value.fract() == 0.0 {
    return format!("{value}.0");
  }
  format!("{value}")
}

/// Emit any value as a single inline TOML value. Bools are lowercased, ints
/// plain, floats via [`repr_float`], strings JSON-quoted, tables
/// `{k = v, ...}`, arrays `[...]`.
///
/// # Errors
/// Fails when the value cannot be represented in TOML (null, NaN, Infinity).
pub fn emit_toml_inline(value: &Val) -> Result<String, String> {
  match value {
    | Val::Bool(b) => Ok(if *b { "true".into() } else { "false".into() }),
    | Val::Int(i) => Ok(i.to_string()),
    | Val::Float(f) => {
      if !f.is_finite() {
        return Err(format!("cannot represent {f} in TOML"));
      }
      Ok(repr_float(*f))
    }
    | Val::Raw(r) => {
      let number = r.parse::<f64>().map_err(|_| format!("cannot represent {r} in TOML"))?;
      if !number.is_finite() {
        return Err(format!("cannot represent {number} in TOML"));
      }
      if number.fract() == 0.0 && !r.contains(['.', 'e', 'E']) {
        Ok(r.clone())
      } else {
        Ok(repr_float(number))
      }
    }
    | Val::Str(s) => Ok(quote_toml(s)),
    | Val::Array(items) => {
      let inner = items
        .iter()
        .map(emit_toml_inline)
        .collect::<Result<Vec<_>, _>>()?
        .join(", ");
      Ok(format!("[{inner}]"))
    }
    | Val::Table(t) => {
      let inner = t
        .iter()
        .map(|(k, v)| {
          emit_toml_inline(v).map(|v| format!("{} = {}", quote_toml(k), v))
        })
        .collect::<Result<Vec<_>, _>>()?
        .join(", ");
      Ok(format!("{{{inner}}}"))
    }
  }
}
