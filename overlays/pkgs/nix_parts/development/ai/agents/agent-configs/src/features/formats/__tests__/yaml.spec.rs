//! YAML parse/emit: array roots (the dsh patch layer), hash roots, sorted
//! keys, safe-plain vs quoted scalars, idempotent emission.

use crate::features::formats::{yaml, Val};

#[test]
fn array_root_emits_top_level_items() {
  let src = "# hdr\n- id: a\n  x: 1\n- id: b\n";
  let (v, header) = yaml::parse(src).expect("parse");
  assert_eq!(header, "# hdr\n");
  let Val::Array(items) = &v else { panic!("array root") };
  assert_eq!(items.len(), 2);
  let out = yaml::emit(&v, &header);
  assert_eq!(out, "# hdr\n- id: a\n  x: 1\n- id: b\n");
}

#[test]
fn keys_are_recursively_sorted() {
  let src = "z: 1\na:\n  y: 1\n  x: 2\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let out = yaml::emit(&v, "");
  let a = out.find("a:").expect("a first");
  let z = out.find("z:").expect("z last");
  assert!(a < z);
  assert!(out.find("x: 2").unwrap() < out.find("y: 1").unwrap());
}

#[test]
fn unsafe_strings_are_quoted() {
  let src = "a: \"true\"\nb: \"123\"\nc: \"plain text\"\nd: \"\"\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let out = yaml::emit(&v, "");
  assert!(out.contains("a: \"true\""));
  assert!(out.contains("b: \"123\""));
  assert!(out.contains("c: plain text"));
  assert!(out.contains("d: \"\""));
}

#[test]
fn empty_containers_and_raw_reals() {
  let src = "a: {}\nb: []\nc: 1.50\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let out = yaml::emit(&v, "");
  assert!(out.contains("a: {}\n"));
  assert!(out.contains("b: []\n"));
  assert!(out.contains("c: 1.50\n"));
}

#[test]
fn emission_is_idempotent() {
  let src = "z: 1\na:\n  k2: true\n  k1: [1, 2]\nm:\n- id: b\n- id: a\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let pass1 = yaml::emit(&v, "");
  let (v2, _) = yaml::parse(&pass1).expect("re-parse");
  let pass2 = yaml::emit(&v2, "");
  assert_eq!(pass1, pass2);
}

#[test]
fn parse_errors_surface() {
  assert!(yaml::parse("a: [unclosed").is_err());
}

#[test]
fn integer_real_and_null_keys_are_stringified() {
  let src = "123: int\n1.5: real\nnull: nul\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let Val::Table(t) = &v else { panic!("table") };
  assert!(t.contains_key("123"), "int key");
  assert!(t.contains_key("1.5"), "real key");
  assert!(t.contains_key("Null"), "null key stringified");
}

#[test]
fn null_values_become_empty_strings() {
  let src = "k:\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let Val::Table(t) = &v else { panic!("table") };
  assert!(matches!(t.get("k"), Some(Val::Str(s)) if s.is_empty()));
}

#[test]
fn nested_arrays_in_maps_emit_indented() {
  let src = "k:\n  - [1, 2]\n  - x\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let out = yaml::emit(&v, "");
  assert!(out.contains("- "), "{out}");
}

#[test]
fn float_scalars_emit_via_to_string() {
  use crate::features::formats::yaml;
  let out = yaml::emit(&Val::Float(2.25), "");
  assert!(out.contains("2.25"));
}

#[test]
fn scalar_roots_emit_as_scalar_documents() {
  use crate::features::formats::yaml;
  let out = yaml::emit(&Val::Str("x".into()), "");
  assert!(out.contains("x"), "{out}");
}

#[test]
fn integer_real_null_and_quoted_keys_are_stringified() {
  let src = "123: int\n1.5: real\nnull: nul\n\"quoted key\": q\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let Val::Table(t) = &v else { panic!("table") };
  assert!(t.contains_key("123"), "int key");
  assert!(t.contains_key("1.5"), "real key");
  assert!(t.contains_key("Null"), "null key");
  assert!(t.contains_key("quoted key"), "quoted key");
}

#[test]
fn null_values_round_trip_as_empty_strings() {
  let src = "k:\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let Val::Table(t) = &v else { panic!("table") };
  assert!(matches!(t.get("k"), Some(Val::Str(s)) if s.is_empty()));
}

#[test]
fn float_scalars_and_escaped_strings_round_trip() {
  let src = "f: 2.25\ns: \"line\\nbreak \\\"q\\\"\"\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let out = yaml::emit(&v, "");
  assert!(out.contains("f: 2.25"), "{out}");
  assert!(out.contains("break \\\"q\\\""), "{out}");
}

#[test]
fn scalar_roots_emit_int_and_float_documents() {
  use crate::features::formats::yaml;
  let out = yaml::emit(&Val::Float(2.25), "");
  assert!(out.contains("2.25"), "{out}");
  let out = yaml::emit(&Val::Int(7), "");
  assert!(out.contains("7"), "{out}");
}

#[test]
fn a_header_without_a_trailing_newline_gets_one() {
  let out = yaml::emit(&Val::Int(1), "# h");
  assert_eq!(out, "# h\n1\n");
}

#[test]
fn bad_tagged_scalars_surface_as_unsupported_nodes() {
  // yaml-rust2 resolves an unconvertible tagged scalar (`!!bool` that is
  // not a bool) to Yaml::BadValue; the value mapping must reject it
  let err = yaml::parse("k: !!bool not-a-bool\n").expect_err("bad tagged scalar");
  assert!(err.contains("BadValue"), "{err}");
  // an unknown alias anchor errors at parse time
  assert!(yaml::parse("*undefined_anchor\n").is_err());
}

#[test]
fn an_empty_stream_has_no_document() {
  let err = yaml::parse("").expect_err("no document");
  assert!(err.contains("no YAML document"), "{err}");
}

#[test]
fn backslashes_and_tabs_are_escaped_in_quoted_scalars() {
  let src = "s: \"a\\\\b\\tc\"\n"; // the value is a\b<TAB>c
  let (v, _) = yaml::parse(src).expect("parse");
  let out = yaml::emit(&v, "");
  assert!(out.contains("\"a\\\\b\\tc\""), "{out}");
}

#[test]
fn empty_table_root_emits_bare_braces() {
  use std::collections::BTreeMap;
  let out = yaml::emit(&Val::Table(BTreeMap::new()), "");
  assert_eq!(out, "{}\n");
}

#[test]
fn array_items_that_are_empty_containers_emit_compactly() {
  let src = "- {}\n- []\n";
  let (v, _) = yaml::parse(src).expect("parse");
  let out = yaml::emit(&v, "");
  assert_eq!(out, "- {}\n- []\n");
}

#[test]
#[should_panic(expected = "emit_scalar_val on non-scalar")]
fn the_scalar_emitter_panics_on_a_non_scalar() {
  let mut out = String::new();
  yaml::__testing::emit_scalar_val(&mut out, &Val::Array(vec![]));
}
