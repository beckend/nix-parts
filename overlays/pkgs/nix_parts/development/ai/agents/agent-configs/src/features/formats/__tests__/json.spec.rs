//! JSON parse/emit: the document must round-trip with sorted keys, raw
//! number tokens, and preserved strings; malformed input must error with a
//! byte position.

use crate::features::formats::{json, Val};

#[test]
fn parses_and_sorts_nested_objects() {
  let v = json::parse(r#"{"b": 1, "a": {"z": [true, null], "y": "s"}}"#).expect("parse");
  let out = json::to_pretty(&v);
  assert_eq!(
    out,
    "{\n  \"a\": {\n    \"y\": \"s\",\n    \"z\": [\n      true,\n      null\n    ]\n  },\n  \"b\": 1\n}\n"
  );
}

#[test]
fn numbers_keep_their_raw_tokens() {
  let v = json::parse(r#"{"big": 123456789012345678901234567890, "f": 1.50, "e": 1e3}"#).expect("parse");
  let out = json::to_pretty(&v);
  assert!(out.contains("\"big\": 123456789012345678901234567890"));
  assert!(out.contains("\"f\": 1.50"));
  assert!(out.contains("\"e\": 1e3"));
}

#[test]
fn strings_round_trip_escapes_and_unicode() {
  let v = json::parse(r#"{"s": "a\"b\\c\nd\teA\u00e9\ud83d\ude00"}"#).expect("parse");
  let Val::Table(map) = &v else { panic!("object") };
  let Val::Str(s) = map.get("s").expect("s member") else { panic!("s is a string"); };
  assert_eq!(s, "a\"b\\c\nd\teAé😀");
  let out = json::to_pretty(&v);
  assert!(out.contains("a\\\"b\\\\c\\nd\\teAé😀"));
}

#[test]
fn empty_containers_emit_compactly() {
  let v = json::parse(r#"{"a": [], "b": {}}"#).expect("parse");
  assert_eq!(json::to_pretty(&v), "{\n  \"a\": [],\n  \"b\": {}\n}\n");
}

#[test]
fn parse_errors_carry_positions() {
  let err = json::parse("{\"a\": 1,}").expect_err("trailing comma");
  assert!(err.contains("byte 8"), "{err}");
  let err = json::parse("nope").expect_err("garbage");
  assert!(err.contains("byte 0"), "{err}");
}

#[test]
fn an_unexpected_byte_errors_at_its_position() {
  let err = json::parse("+").expect_err("unexpected byte");
  assert!(err.contains("unexpected byte at 0"), "{err}");
}

#[test]
fn bad_hex_escapes_error() {
  let err = json::parse(r#""A\uZZZZ""#).expect_err("bad hex escape");
  assert!(err.contains("bad \\u escape"), "{err}");
}

#[test]
fn carriage_returns_are_escaped_in_strings() {
  let out = json::to_pretty(&Val::Str("a\rb".into()));
  assert_eq!(out, "\"a\\rb\"\n");
}

#[test]
fn null_round_trips_verbatim() {
  let v = json::parse("null").expect("parse");
  assert_eq!(json::to_pretty(&v), "null\n");
}

#[test]
fn root_arrays_and_nested_arrays_sort_keys_inside() {
  let v = json::parse(r#"[{"k2": 1, "k1": 2}, [3, {"z": 0, "a": 0}]]"#).expect("parse");
  let out = json::to_pretty(&v);
  assert!(out.find("\"k1\"").unwrap() < out.find("\"k2\"").unwrap());
  assert!(out.find("\"a\"").unwrap() < out.find("\"z\"").unwrap());
}

#[test]
fn rejects_trailing_data_and_malformed_structures() {
  assert!(json::parse("{}garbage").is_err());
  assert!(json::parse("{\"a\" 1}").is_err(), "missing colon");
  assert!(json::parse("{\"a\": 1 \"b\": 2}").is_err(), "missing comma");
  assert!(json::parse("[1 2]").is_err(), "missing comma in array");
  assert!(json::parse("[1,]").is_err(), "trailing comma in array");
}

#[test]
fn parses_false_and_rejects_bad_escapes_and_numbers() {
  assert_eq!(json::parse("false").expect("false"), Val::Bool(false));
  assert!(json::parse("\"\\q\"").is_err(), "bad escape \\q");
  assert!(json::parse("-").is_err(), "invalid number");
}

#[test]
fn escape_variants_round_trip() {
  let v = json::parse(r#"{"all": "q\/b\bf\ff\r\r"}"#).expect("parse");
  let Val::Table(map) = &v else { panic!("object") };
  let Val::Str(s) = map.get("all").expect("all") else { panic!("str") };
  assert_eq!(s, "q/b\u{8}f\u{c}f\r\r");
}

#[test]
fn lone_surrogates_replacement_char() {
  let v = json::parse(r#""\ud800""#).expect("parse");
  assert_eq!(v, Val::Str("\u{FFFD}".into()));
}

#[test]
fn emits_bools_ints_and_floats() {
  let out = json::to_pretty(&Val::Bool(false));
  assert_eq!(out, "false\n");
  let out = json::to_pretty(&Val::Int(42));
  assert_eq!(out, "42\n");
  let out = json::to_pretty(&Val::Float(1.5));
  assert_eq!(out, "1.5\n");
}

#[test]
fn rejects_trailing_data_after_the_root_value() {
  assert!(json::parse("{}garbage").is_err());
}

#[test]
fn object_errors_missing_colon_and_comma() {
  assert!(json::parse("{\"a\" 1}").is_err(), "missing colon");
  assert!(json::parse("{\"a\": 1 \"b\": 2}").is_err(), "missing comma");
}

#[test]
fn array_errors_missing_comma() {
  assert!(json::parse("[1 2]").is_err());
}

#[test]
fn parses_false_literal() {
  assert_eq!(json::parse("false").expect("false"), Val::Bool(false));
}

#[test]
fn unterminated_strings_error() {
  assert!(json::parse("\"abc").is_err());
}

#[test]
fn escape_variants_solidus_backspace_formfeed_and_carriage_return() {
  let v = json::parse(r#"{"all": "a\/b\bf\ff\r\r"}"#).expect("parse");
  let Val::Table(map) = &v else { panic!("object") };
  let Val::Str(s) = map.get("all").expect("all") else { panic!("str") };
  assert_eq!(s, "a/b\u{8}f\u{c}f\r\r");
}

#[test]
fn lone_leading_surrogate_becomes_replacement_char() {
  let v = json::parse(r#""\ud800""#).expect("parse");
  assert_eq!(v, Val::Str("\u{FFFD}".into()));
}

#[test]
fn rejects_a_bare_sign_as_a_number() {
  assert!(json::parse("-").is_err(), "sign without digits");
  assert!(json::parse("-x").is_err(), "sign with garbage");
}

#[test]
fn array_roots_sort_keys_inside_their_objects() {
  let v = json::parse(r#"[{"k2": 1, "k1": 2}]"#).expect("parse");
  let out = json::to_pretty(&v);
  assert!(out.find("\"k1\"").unwrap() < out.find("\"k2\"").unwrap());
}
