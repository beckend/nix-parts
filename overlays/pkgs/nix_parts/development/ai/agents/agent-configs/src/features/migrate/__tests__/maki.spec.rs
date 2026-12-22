//! The maki migration: the rendered `providers.toml` must match the deno
//! tool's output byte-for-byte, and the OAuth mapping must follow the same
//! rules.

use crate::features::formats::{json, toml, Val};
use crate::features::migrate::jsonutil::{
  as_bool, as_int, as_number, as_str, coerce_json, dict_entries, get, is_truthy, plain_dict,
  rename_camel,
};
use crate::features::migrate::maki;
use crate::features::migrate::ordered::{source_order, SourceOrder};
use crate::features::migrate::toml_inline::{emit_toml_inline, quote_toml, repr_float};
use std::collections::BTreeMap;

const SOURCE: &str = include_str!("fixtures/maki/opencode-full.json");
const EXPECTED: &str = include_str!("fixtures/maki/expected-full.toml");
const AUTH: &str = include_str!("fixtures/maki/opencode-auth.json");
const PROVIDERS_WITH_KEYS: &str = include_str!("fixtures/maki/providers-with-keys.toml");
const PROVIDERS_CORRUPT: &str = include_str!("fixtures/maki/providers-corrupt.toml");

/// The source document.
fn source() -> Val {
  json::parse(SOURCE).expect("parse source")
}

/// The order the source states its entries in.
fn order() -> SourceOrder {
  let ordered = json::parse_ordered(SOURCE).expect("parse source");
  source_order(&ordered)
}

/// The deno tool's header names its own generator; the Rust port names
/// itself. Normalize that one line so the rest is compared byte-for-byte.
fn normalize(text: &str) -> String {
  text.replace(
    "by migrate-opencode-to-maki (Deno).",
    "by migrate-opencode-to-maki (agent-configs).",
  )
}

#[test]
fn the_rendered_document_matches_the_deno_ground_truth() {
  let rendered = maki::render(&source(), &BTreeMap::new(), &order());
  assert_eq!(normalize(&rendered), normalize(EXPECTED));
}

#[test]
fn rendering_is_deterministic() {
  let mut keys = BTreeMap::new();
  keys.insert("linken".to_string(), "sk-x".to_string());
  assert_eq!(
    maki::render(&source(), &keys, &order()),
    maki::render(&source(), &keys, &order())
  );
}

#[test]
fn rendering_is_idempotent_over_the_harvested_keys() {
  let rendered = maki::render(&source(), &BTreeMap::new(), &order());
  let (parsed, _) = toml::parse(&rendered).expect("re-parse");
  let keys = maki::harvest_keys(&parsed);
  assert_eq!(maki::render(&source(), &keys, &order()), rendered);
}

/// The models of a provider table: a list of tables, a plain value, or
/// nothing at all.
fn models_of(provider: &Val) -> Vec<&Val> {
  match get(provider, "models") {
    | Some(Val::Array(models)) => models.iter().collect(),
    | Some(other) => {
      assert!(matches!(other, Val::Int(_)), "the models are a plain value");
      Vec::new()
    }
    | None => Vec::new(),
  }
}

#[test]
fn local_providers_use_the_weak_tier_and_the_rest_the_medium_one() {
  let out = maki::render(&source(), &BTreeMap::new(), &order());
  let tiers: Vec<&str> = out
    .lines()
    .filter_map(|l| l.strip_prefix("tier = \""))
    .map(|l| l.trim_end_matches('"'))
    .collect();
  assert!(tiers.iter().all(|t| *t == "weak" || *t == "medium"));
  assert!(tiers.contains(&"weak"));
  assert!(tiers.contains(&"medium"));
  // every model of a local provider is weak; the remote ones are medium
  let (parsed, _) = toml::parse(&out).expect("parse");
  let providers = plain_dict(&parsed).expect("providers");
  for slug in ["linken", "linken-strix-halo-1", "linken-pipeline"] {
    let provider = providers.get(slug).expect("provider");
    let models = models_of(provider);
    assert!(!models.is_empty(), "{slug}");
    for model in models {
      assert_eq!(
        get(model, "tier").and_then(as_str),
        Some("weak"),
        "{slug} model is weak"
      );
    }
  }
  let remote = providers.get("jedai-buildathon").expect("provider");
  for model in models_of(remote) {
    assert_eq!(get(model, "tier").and_then(as_str), Some("medium"));
  }

  // a provider whose models are a plain value carries none, and a provider
  // without models carries none either
  let (odd_parsed, _) = toml::parse("[odd]\nmodels = 5\n").expect("parse");
  let odd = plain_dict(&odd_parsed)
    .expect("providers")
    .get("odd")
    .expect("provider");
  assert!(models_of(odd).is_empty());
  let without = providers.get("acme-no-models").expect("provider");
  assert!(models_of(without).is_empty());
}

#[test]
fn a_provider_without_a_name_falls_back_to_its_slug() {
  let value = json::parse(r#"{"provider":{"bare-slug":{"models":{"m":{}}}}}"#).expect("parse");
  let out = maki::render(&value, &BTreeMap::new(), &SourceOrder::default());
  assert!(out.contains("display_name = \"bare-slug\""), "{out}");
  assert!(out.starts_with("# Generated from ~/.config/opencode/opencode.json by migrate-opencode-to-maki"));
  assert!(out.split('\n').take(6).all(|l| l.starts_with('#')));
  assert!(out.ends_with('\n'));
}

#[test]
fn an_empty_source_still_renders_the_header() {
  let value = json::parse("{}").expect("parse");
  let out = maki::render(&value, &BTreeMap::new(), &SourceOrder::default());
  assert!(out.starts_with("# Generated from"), "{out}");
  assert!(out.ends_with('\n'));
}

#[test]
fn the_protocol_is_inferred_from_the_npm_package() {
  let anthropic = json::parse(r#"{"npm":"@ai-sdk/anthropic"}"#).expect("parse");
  assert_eq!(maki::infer_protocol(&anthropic), "anthropic");
  let openai = json::parse(r#"{"npm":"@ai-sdk/openai-compatible"}"#).expect("parse");
  assert_eq!(maki::infer_protocol(&openai), "openai");
  let other = json::parse(r#"{"npm":"@ai-sdk/google"}"#).expect("parse");
  assert_eq!(maki::infer_protocol(&other), "openai");
  let none = json::parse("{}").expect("parse");
  assert_eq!(maki::infer_protocol(&none), "openai");
}

#[test]
fn the_base_url_is_normalized_per_protocol() {
  let anthropic = json::parse(r#"{"api":"https://api.example.com/anthropic/v1/"}"#).expect("parse");
  assert_eq!(
    maki::normalize_base_url(&anthropic, "anthropic").as_deref(),
    Some("https://api.example.com/anthropic")
  );
  let openai = json::parse(r#"{"options":{"baseURL":"https://api.example.com/v1/"}}"#).expect("parse");
  assert_eq!(
    maki::normalize_base_url(&openai, "openai").as_deref(),
    Some("https://api.example.com/v1")
  );
  // the api key wins over the options
  let both = json::parse(r#"{"api":"https://a.example.com/","options":{"baseURL":"https://b.example.com/"}}"#)
    .expect("parse");
  assert_eq!(
    maki::normalize_base_url(&both, "openai").as_deref(),
    Some("https://a.example.com")
  );
  let none = json::parse("{}").expect("parse");
  assert_eq!(maki::normalize_base_url(&none, "openai"), None);
}

#[test]
fn the_effort_fragment_is_spelled_for_the_openai_wire() {
  let camel = json::parse(r#"{"reasoningEffort":"high"}"#).expect("parse");
  let fragment = maki::effort_fragment(&camel);
  assert_eq!(fragment.get("reasoning_effort").and_then(as_str), Some("high"));

  // the anthropic spelling is renamed to the openai one
  let effort = json::parse(r#"{"effort":"low"}"#).expect("parse");
  let fragment = maki::effort_fragment(&effort);
  assert_eq!(fragment.get("reasoning_effort").and_then(as_str), Some("low"));
  assert!(!fragment.contains_key("effort"));

  // a JSON-encoded fragment is parsed
  let encoded = json::parse(r#"{"reasoningEffort":"{\"reasoning_effort\":\"x\",\"max\":2}"}"#)
    .expect("parse");
  let fragment = maki::parse_variant_fragment(get(&encoded, "reasoningEffort").expect("value"));
  assert_eq!(fragment.get("max").and_then(as_int), Some(2));

  // a bare word becomes the effort itself
  let bare = json::parse(r#"{"reasoningEffort":"medium"}"#).expect("parse");
  let fragment = maki::parse_variant_fragment(get(&bare, "reasoningEffort").expect("value"));
  assert_eq!(fragment.get("reasoning_effort").and_then(as_str), Some("medium"));

  // the non-finite sentinels carry no fragment
  for sentinel in ["NaN", "Infinity", "-Infinity"] {
    let value = json::parse(&format!("\"{sentinel}\"")).expect("parse");
    let fragment = maki::parse_variant_fragment(&value);
    assert!(fragment.is_empty(), "{sentinel}");
  }

  // a number is no fragment at all
  let number = json::parse("123").expect("parse");
  assert!(maki::parse_variant_fragment(&number).is_empty());
}

#[test]
fn the_thinking_fields_are_emitted_for_the_openai_path_only() {
  let model = json::parse(
    r#"{"variants":{"high":{"reasoningEffort":"high"},"low":{"reasoningEffort":"low"},"nope":{"x":1}}}"#,
  )
  .expect("parse");
  let fragments = maki::thinking_fields(&model, "openai", &[]).expect("fragments");
  assert_eq!(fragments.len(), 2);
  assert!(fragments.iter().any(|(name, _)| name == "high"));
  assert!(fragments.iter().any(|(name, _)| name == "low"));
  assert!(maki::thinking_fields(&model, "anthropic", &[]).is_none());

  let lines = maki::emit_thinking_fields(&fragments, "acme");
  assert_eq!(lines[0], "");
  assert_eq!(lines[1], "[acme.models.thinking_fields]");
  assert!(lines.iter().any(|l| l.starts_with("high = ")), "{lines:?}");
}

#[test]
fn an_interleaved_provider_gets_the_adaptive_and_off_fragments() {
  let model = json::parse(
    r#"{"reasoning":true,"interleaved":{"field":"reasoning_content"},"variants":{"high":{"reasoningEffort":"high"}}}"#,
  )
  .expect("parse");
  let fragments = maki::thinking_fields(&model, "openai", &[]).expect("fragments");
  assert!(fragments.iter().any(|(name, _)| name == "adaptive"));
  assert!(fragments.iter().any(|(name, _)| name == "off"));
  let adaptive = fragments
    .iter()
    .find(|(name, _)| name == "adaptive")
    .map(|(_, fields)| fields)
    .expect("adaptive");
  assert_eq!(
    get(adaptive, "reasoning_content").and_then(as_str),
    Some("")
  );
}

#[test]
fn a_model_without_thinking_states_emits_no_fragments() {
  let model = json::parse(r#"{"variants":{}}"#).expect("parse");
  assert!(maki::thinking_fields(&model, "openai", &[]).is_none());
  // the interleaved branch needs reasoning to be true
  let model = json::parse(r#"{"reasoning":false,"interleaved":{"field":"x"}}"#).expect("parse");
  assert!(maki::thinking_fields(&model, "openai", &[]).is_none());
  // a non-string field name still renders
  let model = json::parse(r#"{"reasoning":true,"interleaved":{"field":7}}"#).expect("parse");
  let fragments = maki::thinking_fields(&model, "openai", &[]).expect("fragments");
  assert!(fragments.iter().any(|(name, _)| name == "adaptive"));
  // the source order of the modes is kept
  let model = json::parse(r#"{"variants":{"low":{"reasoningEffort":"low"},"high":{"reasoningEffort":"high"}}}"#)
    .expect("parse");
  let order = vec!["low".to_string(), "high".to_string()];
  let fragments = maki::thinking_fields(&model, "openai", &order).expect("fragments");
  assert_eq!(
    fragments.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>(),
    vec!["low".to_string(), "high".to_string()]
  );
}

#[test]
fn the_vision_probes_mark_the_model() {
  assert!(maki::vision_input(Some(&json::parse(r#"["image"]"#).expect("parse"))));
  assert!(maki::vision_input(Some(&json::parse(r#""image,pdf""#).expect("parse"))));
  assert!(maki::vision_input(Some(&json::parse(r#"{"image":{}}"#).expect("parse"))));
  assert!(!maki::vision_input(Some(&json::parse(r#"["text"]"#).expect("parse"))));
  assert!(!maki::vision_input(Some(&json::parse("42").expect("parse"))));
  assert!(!maki::vision_input(None));
}

#[test]
fn a_model_emits_its_limits_flags_and_pricing() {
  let model = json::parse(
    r#"{"id":"m1","limit":{"context":1048576,"output":4096},"tool_call":true,"reasoning":true,"modalities":{"input":["image"]},"cost":{"input":0.5,"output":1.25,"cache_read":0.01}}"#,
  )
  .expect("parse");
  let lines = maki::emit_model("m1", &model, "medium", "openai", "acme", &[]);
  let text = lines.join("\n");
  assert!(text.contains("[[acme.models]]"), "{text}");
  assert!(text.contains("id = \"m1\""));
  assert!(text.contains("tier = \"medium\""));
  assert!(text.contains("context_window = 1048576"));
  assert!(text.contains("max_output_tokens = 4096"));
  assert!(text.contains("supports_tool_examples = true"));
  assert!(text.contains("supports_thinking = true"));
  assert!(text.contains("requires_thinking = false"));
  assert!(text.contains("supports_vision = true"));
  assert!(text.contains("pricing_input = 0.5"), "{text}");
  assert!(text.contains("pricing_output = 1.25"));
  assert!(text.contains("pricing_cache_read = 0.01"));
  assert!(!text.contains("pricing_cache_write"));

  // reasoning false states only the negative flag
  let model = json::parse(r#"{"reasoning":false}"#).expect("parse");
  let text = maki::emit_model("m2", &model, "weak", "anthropic", "acme", &[]).join("\n");
  assert!(text.contains("supports_thinking = false"));
  assert!(!text.contains("requires_thinking"));
  assert!(text.contains("tier = \"weak\""));
  assert!(text.contains("id = \"m2\""));
}

#[test]
fn the_api_keys_are_harvested_from_a_providers_document() {
  let (parsed, _) = toml::parse(PROVIDERS_WITH_KEYS).expect("parse");
  let keys = maki::harvest_keys(&parsed);
  assert_eq!(
    keys.get("minimax-global").map(String::as_str),
    Some("sk-test-minimax-123")
  );
  assert_eq!(
    keys.get("zhipuai-coding-plan-custom").map(String::as_str),
    Some("sk-test-zhipu-456")
  );
  // a blank key is no key
  assert!(!keys.contains_key("linken"));
  assert_eq!(keys.len(), 2);
}

#[test]
fn a_corrupt_providers_document_yields_no_keys() {
  assert!(toml::parse(PROVIDERS_CORRUPT).is_err());
  let value = json::parse("{}").expect("parse");
  assert!(maki::harvest_keys(&value).is_empty());
}

#[test]
fn the_auth_store_yields_the_api_keys() {
  let auth = json::parse(AUTH).expect("parse");
  let keys = maki::load_auth_keys(&auth);
  assert_eq!(keys.get("deepseek").map(String::as_str), Some("sk-test-deepseek-0001"));
  assert_eq!(keys.len(), 1);
}

#[test]
fn an_oauth_entry_maps_to_maki_credentials() {
  let auth = json::parse(AUTH).expect("parse");
  let entry = get(&auth, "github-copilot").expect("entry");
  let creds = maki::map_oauth_entry(entry).expect("creds");
  assert_eq!(creds.api_key, "gho_test_copilotAccessToken0001");
  assert_eq!(creds.host.as_deref(), Some("hexagon.ghe.com"));

  // the public github host is maki's default and is left out
  let cloud = get(&auth, "github-copilot-cloud").expect("entry");
  let creds = maki::map_oauth_entry(cloud).expect("creds");
  assert_eq!(creds.host, None);

  // the refresh token wins over the access token
  let divergent = get(&auth, "github-copilot-divergent").expect("entry");
  let creds = maki::map_oauth_entry(divergent).expect("creds");
  assert_eq!(creds.api_key, "gho_test_longLivedRefreshToken");

  // an enterprise URL is normalized to a bare host
  let refresh_only = get(&auth, "github-copilot-refresh-only").expect("entry");
  let creds = maki::map_oauth_entry(refresh_only).expect("creds");
  assert_eq!(creds.api_key, "gho_test_refreshOnlyToken");
  assert_eq!(creds.host.as_deref(), Some("upper.example.ghe.com"));

  // an entry without a token is no credential
  let empty = get(&auth, "github-copilot-empty").expect("entry");
  assert!(maki::map_oauth_entry(empty).is_none());
}

#[test]
fn the_slug_mapping_and_builtin_list_are_followed() {
  assert_eq!(maki::maki_slug("github-copilot"), "copilot");
  assert_eq!(maki::maki_slug("deepseek"), "deepseek");
  assert!(maki::is_builtin_slug("copilot"));
  assert!(!maki::is_builtin_slug("deepseek"));
}

#[test]
fn the_credentials_file_is_rendered_the_way_maki_reads_it() {
  let creds = maki::MakiCredentials {
    api_key: "gho_test".to_string(),
    host: None,
  };
  assert_eq!(
    maki::render_maki_credentials(&creds),
    "{\n  \"api_key\": \"gho_test\"\n}\n"
  );
  let creds = maki::MakiCredentials {
    api_key: "gho_test".to_string(),
    host: Some("hexagon.ghe.com".to_string()),
  };
  assert_eq!(
    maki::render_maki_credentials(&creds),
    "{\n  \"api_key\": \"gho_test\",\n  \"host\": \"hexagon.ghe.com\"\n}\n"
  );
}

#[test]
fn the_inline_toml_writer_matches_the_python_formatting() {
  assert_eq!(quote_toml("plain"), "\"plain\"");
  assert_eq!(quote_toml("a\"b\\c"), "\"a\\\"b\\\\c\"");
  assert_eq!(quote_toml("tab\there"), "\"tab\\there\"");
  assert_eq!(quote_toml("nl\n"), "\"nl\\n\"");
  // non-ASCII is escaped, astral characters as a surrogate pair
  assert_eq!(quote_toml("é"), "\"\\u00e9\"");
  assert_eq!(quote_toml("😀"), "\"\\ud83d\\ude00\"");

  assert_eq!(repr_float(1.5), "1.5");
  assert_eq!(repr_float(1048576.0), "1048576.0");
  assert_eq!(repr_float(1e-5), "1e-05");
  assert_eq!(repr_float(1.5e20), "1.5e+20");
  assert_eq!(repr_float(0.0), "0.0");

  let value = json::parse(r#"{"a":1,"b":"s"}"#).expect("parse");
  assert_eq!(
    emit_toml_inline(&value).expect("inline"),
    "{\"a\" = 1, \"b\" = \"s\"}"
  );
  let value = json::parse(r#"[1,"two"]"#).expect("parse");
  assert_eq!(emit_toml_inline(&value).expect("inline"), "[1, \"two\"]");
  let value = json::parse("true").expect("parse");
  assert_eq!(emit_toml_inline(&value).expect("inline"), "true");
  assert!(emit_toml_inline(&Val::Raw("null".into())).is_err());
}

#[test]
fn the_json_helpers_read_the_value_tree() {
  assert!(is_truthy(&Val::Str("x".into())));
  assert!(!is_truthy(&Val::Str(String::new())));
  assert!(is_truthy(&Val::Int(1)));
  assert!(!is_truthy(&Val::Int(0)));
  assert!(is_truthy(&Val::Float(0.5)));
  assert!(!is_truthy(&Val::Float(0.0)));
  assert!(is_truthy(&Val::Bool(true)));
  assert!(!is_truthy(&Val::Bool(false)));
  assert!(is_truthy(&Val::Raw("1".into())));
  assert!(!is_truthy(&Val::Raw("0".into())));
  assert!(is_truthy(&Val::Array(vec![Val::Int(1)])));
  assert!(!is_truthy(&Val::Array(vec![])));
  assert!(is_truthy(&Val::Table(BTreeMap::from([("a".into(), Val::Int(1))]))));
  assert!(!is_truthy(&Val::Table(BTreeMap::new())));

  assert_eq!(as_int(&Val::Raw("1048576".into())), Some(1048576));
  assert_eq!(as_int(&Val::Raw("1.5".into())), None);
  assert_eq!(as_int(&Val::Float(2.0)), Some(2));
  assert_eq!(as_number(&Val::Int(3)), Some(3.0));
  assert_eq!(as_number(&Val::Str("x".into())), None);

  assert_eq!(rename_camel("reasoningEffort"), "reasoning_effort");
  assert_eq!(rename_camel("other"), "other");

  let value = json::parse(r#"{"reasoningEffort":{"nested":{"reasoningEffort":1}}}"#).expect("parse");
  let coerced = coerce_json(&value);
  assert!(get(&coerced, "reasoning_effort").is_some());
  assert!(get(&coerced, "reasoningEffort").is_none());
  let nested = get(&coerced, "reasoning_effort").expect("value");
  assert!(get(nested, "nested").is_some());

  let value = json::parse(r#"{"a":1}"#).expect("parse");
  assert_eq!(dict_entries(&value).len(), 1);
  assert!(dict_entries(&json::parse("[]").expect("parse")).is_empty());
}

#[test]
fn the_variant_effort_is_read_under_either_spelling() {
  let both = json::parse(r#"{"reasoningEffort":"high","effort":"low"}"#).expect("parse");
  assert_eq!(
    maki::variant_effort(&both).and_then(as_str),
    Some("high"),
    "the openai spelling wins"
  );
  let neither = json::parse(r#"{"other":1}"#).expect("parse");
  assert!(maki::variant_effort(&neither).is_none());
}

#[test]
fn the_effort_fragment_of_a_dict_is_renamed_for_the_wire() {
  // a dict fragment is renamed, not stringified
  let value = json::parse(r#"{"reasoningEffort":{"reasoningEffort":1}}"#).expect("parse");
  let fragment = maki::parse_variant_fragment(&value);
  assert_eq!(fragment.len(), 1);
  assert!(fragment.contains_key("reasoning_effort"));

  // a dict fragment that spells the effort the anthropic way is renamed
  // to the openai one
  let payload = json::parse(r#"{"reasoningEffort":{"effort":"low"}}"#).expect("parse");
  let fragment = maki::effort_fragment(&payload);
  assert_eq!(fragment.get("reasoning_effort").and_then(as_str), Some("low"));
  assert!(!fragment.contains_key("effort"));
}

#[test]
fn a_fragment_that_is_not_a_fragment_is_no_fragment() {
  // a JSON string that decodes to a number carries no fragment
  let value = json::parse(r#""123""#).expect("parse");
  assert!(maki::parse_variant_fragment(&value).is_empty());
  // a bare number neither
  let value = json::parse("123").expect("parse");
  assert!(maki::parse_variant_fragment(&value).is_empty());
}

#[test]
fn a_variant_that_is_not_a_table_states_no_thinking() {
  let model = json::parse(r#"{"variants":{"high":"not a table"}}"#).expect("parse");
  assert!(maki::thinking_fields(&model, "openai", &[]).is_none());
}

#[test]
fn the_source_order_may_name_entries_the_document_lacks() {
  // an order that names a model and a provider the source does not carry
  let mut order = SourceOrder::default();
  order.providers.push("acme".to_string());
  order.providers.push("ghost".to_string());
  order.models.insert("acme".to_string(), vec!["m".to_string(), "ghost".to_string()]);
  let value = json::parse(r#"{"provider":{"acme":{"models":{"m":{}}}}}"#).expect("parse");
  let out = maki::render(&value, &BTreeMap::new(), &order);
  assert!(out.contains("[acme]"), "{out}");
  assert!(!out.contains("ghost"), "{out}");
}

#[test]
fn the_harvest_skips_entries_that_carry_no_key() {
  let value = json::parse(
    r#"{"acme":{"api_key":"sk-1"},"blank":{"api_key":""},"none":{},"odd":{"api_key":42},"scalar":"x"}"#,
  )
  .expect("parse");
  let keys = maki::harvest_keys(&value);
  assert_eq!(keys.get("acme").map(String::as_str), Some("sk-1"));
  // a key that is not a string is carried as its debug form
  assert_eq!(keys.get("odd").map(String::as_str), Some("42"));
  assert_eq!(keys.len(), 2);
}

#[test]
fn the_auth_store_skips_entries_that_carry_no_key() {
  let value = json::parse(
    r#"{"a":{"type":"api"},"b":{"type":"api","key":""},"c":{"type":"oauth"},"d":{"type":"api","key":"sk-2"},"e":"scalar"}"#,
  )
  .expect("parse");
  let keys = maki::load_auth_keys(&value);
  assert_eq!(keys.get("d").map(String::as_str), Some("sk-2"));
  assert_eq!(keys.len(), 1);
}

#[test]
fn an_entry_that_is_not_an_object_is_no_credential() {
  let value = json::parse(r#""scalar""#).expect("parse");
  assert!(!maki::is_oauth_entry(Some(&value)));
  assert!(maki::map_oauth_entry(&value).is_none());
}

#[test]
fn the_credentials_file_escapes_what_json_stringify_escapes() {
  let creds = maki::MakiCredentials {
    api_key: "a\"b\\c\nd\te".to_string(),
    host: None,
  };
  let text = maki::render_maki_credentials(&creds);
  assert!(text.contains("\"api_key\": \"a\\\"b\\\\c\\nd\\te\""), "{text}");
}

#[test]
fn the_inline_toml_writer_covers_every_value_kind() {
  assert_eq!(emit_toml_inline(&Val::Int(7)).expect("int"), "7");
  assert_eq!(emit_toml_inline(&Val::Float(2.5)).expect("float"), "2.5");
  assert!(emit_toml_inline(&Val::Float(f64::NAN)).is_err());
  assert_eq!(emit_toml_inline(&Val::Raw("1.50".into())).expect("raw"), "1.5");
  assert!(emit_toml_inline(&Val::Raw("Infinity".into())).is_err());
  assert!(emit_toml_inline(&Val::Raw("null".into())).is_err());
  let table = json::parse(r#"{"a":1}"#).expect("parse");
  assert_eq!(emit_toml_inline(&table).expect("table"), "{\"a\" = 1}");
  assert_eq!(quote_toml("a\u{8}b\u{c}"), "\"a\\bb\\f\"");
  assert_eq!(quote_toml("a\rb"), "\"a\\rb\"");
}

#[test]
fn the_json_helpers_read_the_values_the_migration_needs() {
  assert_eq!(as_str(&Val::Str("x".into())), Some("x"));
  assert_eq!(as_str(&Val::Int(1)), None);
  assert_eq!(as_number(&Val::Float(1.5)), Some(1.5));
  assert_eq!(as_int(&Val::Int(3)), Some(3));
  assert_eq!(as_int(&Val::Str("3".into())), None);
  let array = coerce_json(&json::parse(r#"[{"reasoningEffort":1}]"#).expect("parse"));
  let scalar = coerce_json(&json::parse(r#""text""#).expect("parse"));
  for value in [&array, &scalar] {
    match value {
      | Val::Array(items) => assert!(get(&items[0], "reasoning_effort").is_some()),
      | other => assert!(matches!(other, Val::Str(_)), "the coerced value is a string"),
    }
  }
}

#[test]
fn the_source_order_reads_a_document_without_providers() {
  let ordered = json::parse_ordered("{}").expect("parse");
  let order = source_order(&ordered);
  assert!(order.providers.is_empty());
  let ordered = json::parse_ordered(r#"{"provider":{"acme":{"models":{"m":{"variants":{"high":{}}}}}}}"#)
    .expect("parse");
  let order = source_order(&ordered);
  assert_eq!(order.providers, vec!["acme".to_string()]);
  assert_eq!(order.models.get("acme").cloned(), Some(vec!["m".to_string()]));
  assert_eq!(
    order.variants.get("acme/m").cloned(),
    Some(vec!["high".to_string()])
  );
}

#[test]
fn a_variant_that_already_states_the_adaptive_mode_is_not_overwritten() {
  let model = json::parse(
    r#"{"reasoning":true,"interleaved":{"field":"reasoning_content"},"variants":{"adaptive":{"reasoningEffort":"auto"}}}"#,
  )
  .expect("parse");
  let fragments = maki::thinking_fields(&model, "openai", &[]).expect("fragments");
  // the variant's own fragment stands
  let adaptive = fragments
    .iter()
    .find(|(name, _)| name == "adaptive")
    .map(|(_, fields)| fields)
    .expect("adaptive");
  assert_eq!(
    get(adaptive, "reasoning_effort").and_then(as_str),
    Some("auto")
  );
}

#[test]
fn a_fragment_that_cannot_be_emitted_is_skipped() {
  // a fragment that is not a table states nothing
  let fragments = vec![("odd".to_string(), Val::Int(1))];
  let lines = maki::emit_thinking_fields(&fragments, "acme");
  assert_eq!(lines, vec![String::new(), "[acme.models.thinking_fields]".to_string()]);

  // a fragment whose value cannot be written inline is skipped too
  let mut nested = BTreeMap::new();
  nested.insert("deep".to_string(), Val::Raw("null".into()));
  let fragments = vec![("odd".to_string(), Val::Table(nested))];
  let lines = maki::emit_thinking_fields(&fragments, "acme");
  assert_eq!(lines.len(), 2);
}

#[test]
fn the_harvest_carries_a_key_of_any_scalar_kind() {
  let value = json::parse(
    r#"{"a":{"api_key":7},"b":{"api_key":1.5},"c":{"api_key":true},"d":{"api_key":["x"]}}"#,
  )
  .expect("parse");
  let keys = maki::harvest_keys(&value);
  assert_eq!(keys.get("a").map(String::as_str), Some("7"));
  assert_eq!(keys.get("b").map(String::as_str), Some("1.5"));
  assert_eq!(keys.get("c").map(String::as_str), Some("true"));
  // a key that is not a scalar at all is carried as its debug form
  assert!(keys.contains_key("d"));
  assert_eq!(keys.len(), 4);
}

#[test]
fn an_absent_entry_is_no_credential() {
  assert!(!maki::is_oauth_entry(None));
  assert!(maki::map_oauth_entry(&Val::Int(1)).is_none());
}

#[test]
fn the_credentials_file_escapes_a_carriage_return() {
  let creds = maki::MakiCredentials {
    api_key: "a\rb".to_string(),
    host: None,
  };
  let text = maki::render_maki_credentials(&creds);
  assert!(text.contains("\"api_key\": \"a\\rb\""), "{text}");
}

#[test]
fn the_json_helpers_read_the_boolean_kind() {
  assert_eq!(as_bool(&Val::Bool(true)), Some(true));
  assert_eq!(as_bool(&Val::Int(1)), None);
}

#[test]
fn a_variant_that_already_states_the_off_mode_is_not_overwritten() {
  let model = json::parse(
    r#"{"reasoning":true,"interleaved":{"field":"reasoning_content"},"variants":{"off":{"reasoningEffort":"none"}}}"#,
  )
  .expect("parse");
  let fragments = maki::thinking_fields(&model, "openai", &[]).expect("fragments");
  let off = fragments
    .iter()
    .find(|(name, _)| name == "off")
    .map(|(_, fields)| fields)
    .expect("off");
  assert_eq!(
    get(off, "reasoning_effort").and_then(as_str),
    Some("none")
  );
}

#[test]
fn a_fragment_with_a_value_that_cannot_be_written_is_skipped() {
  // a null nested in the fragment cannot be written inline
  let mut nested = BTreeMap::new();
  nested.insert("deep".to_string(), Val::Table(BTreeMap::from([(
    "x".to_string(),
    Val::Raw("null".into()),
  )])));
  let fragments = vec![("odd".to_string(), Val::Table(nested))];
  let lines = maki::emit_thinking_fields(&fragments, "acme");
  assert_eq!(lines.len(), 2);
}

#[test]
fn the_harvest_carries_a_numeric_key() {
  let mut provider = BTreeMap::new();
  provider.insert("api_key".to_string(), Val::Int(42));
  let mut document = BTreeMap::new();
  document.insert("acme".to_string(), Val::Table(provider));
  let keys = maki::harvest_keys(&Val::Table(document));
  assert_eq!(keys.get("acme").map(String::as_str), Some("42"));

  let mut provider = BTreeMap::new();
  provider.insert("api_key".to_string(), Val::Float(1.5));
  let mut document = BTreeMap::new();
  document.insert("acme".to_string(), Val::Table(provider));
  let keys = maki::harvest_keys(&Val::Table(document));
  assert_eq!(keys.get("acme").map(String::as_str), Some("1.5"));
}

#[test]
fn a_source_without_providers_has_no_order() {
  let ordered = json::parse_ordered(r#"{"provider":"not an object"}"#).expect("parse");
  let order = source_order(&ordered);
  assert!(order.providers.is_empty());
  assert!(order.models.is_empty());
}

#[test]
fn a_variant_that_states_no_effort_states_no_thinking() {
  // the effort is an empty object, so the fragment is empty
  let model = json::parse(r#"{"variants":{"high":{"reasoningEffort":{}}}}"#).expect("parse");
  assert!(maki::thinking_fields(&model, "openai", &[]).is_none());
}
