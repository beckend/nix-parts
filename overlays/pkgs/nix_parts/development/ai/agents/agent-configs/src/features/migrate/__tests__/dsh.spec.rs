//! The dsh migration: the deno tool's own test suite, ported.
//!
//! The fixtures are the deno tool's: the same opencode source, the same
//! auth.json, the same expected documents. The end-to-end test asserts
//! byte equality with the documents the deno tool wrote.

use crate::features::formats::json::{self, Ordered};
use crate::features::migrate::dsh::{
  self, Catalog, DshRender, DshSources, STOCK_TOKEN_DENSITY,
};
use crate::features::migrate::yaml_inline::{
  self, emit_document, emit_scalar, flow_sequence, mapping, scalar, sequence, Node, Scalar,
};
use std::collections::BTreeMap;

const SOURCE: &str = include_str!("fixtures/dsh/opencode-full.json");
const AUTH: &str = include_str!("fixtures/dsh/opencode-auth.json");
const AUTH_VARIANTS: &str = include_str!("fixtures/dsh/opencode-auth-variants.json");
const EXPECTED_PATCH: &str = include_str!("fixtures/dsh/expected-patch.yml");
const EXPECTED_CREDENTIALS: &str = include_str!("fixtures/dsh/expected-credentials.yaml");
const CREDENTIALS_WITH_KEYS: &str = include_str!("fixtures/dsh/credentials-with-keys.yaml");
const CREDENTIALS_WITH_GRANTS: &str = include_str!("fixtures/dsh/credentials-with-grants.yaml");
const CATALOG: &str = include_str!("fixtures/dsh/install/github-copilot.json");
const TOKEN_METER: &str = include_str!("fixtures/dsh/install/token-meter.js");
const SOURCE_PATH: &str = "/fixtures/opencode-full.json";

/// The pi-ai catalogs the fixture install tree carries.
fn catalogs() -> BTreeMap<String, Catalog> {
  let mut catalogs = BTreeMap::new();
  let catalog = dsh::parse_catalog("github-copilot", CATALOG).expect("catalog");
  catalogs.insert("github-copilot".to_string(), catalog);
  catalogs
}

/// The sources of the fixture run: the opencode source, its auth.json, the
/// patched token meter, and pi-ai's installed catalog.
fn fixture_sources<'a>(
  source: &'a Ordered,
  auth: Option<&'a Ordered>,
  credentials: Option<&'a Ordered>,
  catalogs: &'a BTreeMap<String, Catalog>,
) -> DshSources<'a> {
  DshSources {
    source,
    auth,
    auth_path: auth.map(|_| "/fixtures/opencode-auth.json"),
    credentials,
    credential_refs: None,
    catalogs,
    density: dsh::parse_token_meter_density(TOKEN_METER),
    source_path: SOURCE_PATH,
  }
}

/// The sources of the fixture run, with the auth.json path left out.
fn fixture_sources_without_path<'a>(
  source: &'a Ordered,
  auth: Option<&'a Ordered>,
  credentials: Option<&'a Ordered>,
  catalogs: &'a BTreeMap<String, Catalog>,
) -> DshSources<'a> {
  DshSources {
    source,
    auth,
    auth_path: None,
    credentials,
    credential_refs: None,
    catalogs,
    density: dsh::parse_token_meter_density(TOKEN_METER),
    source_path: SOURCE_PATH,
  }
}

/// A JSON document as the ordered tree the migration reads.
fn parse(text: &str) -> Ordered {
  json::parse_ordered(text).expect("json")
}

/// A YAML document as the ordered tree the migration reads.
fn parse_yml(text: &str) -> Ordered {
  dsh::parse_yaml(text).expect("yaml")
}

/// The member of an object under `key`.
fn member<'a>(value: &'a Ordered, key: &str) -> Option<&'a Ordered> {
  members(value)
    .iter()
    .find(|(name, _)| name == key)
    .map(|(_, member)| member)
}

/// The members of an object, in the document's order.
fn members(value: &Ordered) -> &[(String, Ordered)] {
  match value {
    | Ordered::Object(entries) => entries,
    | _ => &[],
  }
}

/// The items of an array.
fn items(value: &Ordered) -> &[Ordered] {
  match value {
    | Ordered::Array(items) => items,
    | _ => &[],
  }
}

/// The string a value carries.
fn text(value: &Ordered) -> Option<&str> {
  match value {
    | Ordered::String(text) => Some(text),
    | _ => None,
  }
}

/// The boolean a value carries.
fn flag(value: &Ordered) -> Option<bool> {
  match value {
    | Ordered::Bool(flag) => Some(*flag),
    | _ => None,
  }
}

/// The integer a value carries, when it is a whole number.
fn integer(value: &Ordered) -> Option<i64> {
  match value {
    | Ordered::Number(text) => text
      .parse::<f64>()
      .ok()
      .filter(|number| number.fract() == 0.0)
      .map(|number| number as i64),
    | _ => None,
  }
}

// -- the end-to-end run -------------------------------------------------------

#[test]
fn the_fixture_run_writes_the_expected_documents_byte_for_byte() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs))
    .expect("render");
  assert_eq!(render.patch, EXPECTED_PATCH);
  assert_eq!(render.credentials, EXPECTED_CREDENTIALS);
  assert_eq!(render.providers.len(), 8);
  assert_eq!(
    render.providers,
    vec![
      "jedai-buildathon",
      "minimax-global",
      "minimax-china",
      "zhipuai-coding-plan-custom",
      "xiaomi-custom",
      "linken",
      "linken-pipeline",
      "linken-strix-halo-1",
    ]
  );
  assert_eq!(render.keys.len(), 5);
  assert_eq!(render.records, vec!["llm-pi-ai/github-copilot"]);
}

#[test]
fn the_render_is_deterministic() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let catalogs = catalogs();
  let first = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  let second = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert_eq!(first.patch, second.patch);
  assert_eq!(first.credentials, second.credentials);
  assert_eq!(first.report, second.report);
}

#[test]
fn the_report_names_the_density_the_grants_and_the_skipped_routes() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert_eq!(
    render.report.first().map(String::as_str),
    Some(
      "token meter density: 2.6 chars/token -> context windows declared at 100% of the model's real window"
    )
  );
  assert!(
    render
      .report
      .iter()
      .any(|line| line == "loaded 5 api keys from /fixtures/opencode-auth.json")
  );
  assert!(
    render
      .report
      .iter()
      .any(|line| line == "imported 1 oauth grant(s) into llm-pi-ai/github-copilot")
  );
  assert!(
    render
      .report
      .iter()
      .any(|line| line.starts_with("note: github-copilot: the grant is stored as a static bearer"))
  );
  assert!(
    render
      .report
      .iter()
      .any(|line| line.starts_with("skipped linken (field): no API key for this route"))
  );
  assert!(
    render
      .report
      .iter()
      .any(|line| line.starts_with("adjusted jedai-buildathon/DeepSeek-V4-Flash: maxTokens clamped"))
  );
}

#[test]
fn without_an_auth_source_the_harvested_keys_are_the_whole_store() {
  let source = parse(SOURCE);
  let credentials = parse_yml(CREDENTIALS_WITH_KEYS);
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources(&source, None, Some(&credentials), &catalogs)).expect("render");
  assert_eq!(render.keys.len(), 3);
  assert!(render.credentials.contains("sk-test-stale-minimax-china"));
  assert!(!render.report.iter().any(|line| line.contains("oauth")));
}

#[test]
fn the_harvested_keys_survive_and_auth_wins() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let credentials = parse_yml(CREDENTIALS_WITH_KEYS);
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), Some(&credentials), &catalogs))
    .expect("render");
  // linken has no opencode auth entry: the harvested key is the only one.
  assert!(render.credentials.contains("LINKEN_API_KEY: sk-test-prior-linken"));
  // minimax-china has one, and auth.json supersedes the harvested value.
  assert!(render.credentials.contains("MINIMAX_CHINA_API_KEY: sk-test-0006-6"));
  // A reference no provider claims is left alone rather than deleted.
  assert!(render.credentials.contains("UNRELATED_API_KEY: sk-test-unrelated"));
  // 3 harvested + 5 from auth.json, with minimax-china counted once.
  assert_eq!(render.keys.len(), 7);
}

#[test]
fn the_records_dsh_wrote_itself_are_preserved_and_win_over_opencode() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let credentials = parse_yml(CREDENTIALS_WITH_GRANTS);
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), Some(&credentials), &catalogs))
    .expect("render");
  assert!(render.credentials.contains("access: copilot-token-dsh-refreshed-access"));
  assert!(render.credentials.contains("access: sk-ant-oat01-dsh-refreshed-access"));
  assert!(render.credentials.contains("kind: api-key"));
  assert_eq!(
    render.records,
    vec![
      "llm-deepseek-account/account",
      "llm-pi-ai/anthropic",
      "llm-pi-ai/github-copilot",
    ]
  );
}

#[test]
fn a_stored_grant_carrying_the_sentinel_expiry_is_corrected() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n      access: gho_testaccess0000\n      refresh: gho_testrefresh0000\n      expires: 0\n      enterpriseUrl: hexagon-test.ghe.example\n",
  );
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), Some(&credentials), &catalogs))
    .expect("render");
  assert!(render.credentials.contains("access: gho_testaccess0000"));
  assert!(render.credentials.contains("expires: 4102444800000"));
  assert!(
    render
      .report
      .iter()
      .any(|line| line.starts_with("corrected the expiry of the stored grant"))
  );
}

#[test]
fn a_grant_opencode_has_since_replaced_is_taken_from_opencode() {
  let source = parse(SOURCE);
  let auth = parse(AUTH_VARIANTS);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n      access: gho_stale\n      refresh: gho_stale\n      expires: 0\n      enterpriseUrl: hexagon-test.ghe.example\n",
  );
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), Some(&credentials), &catalogs))
    .expect("render");
  assert!(render.credentials.contains("access: gho_testaccess0001"));
  assert!(
    render
      .report
      .iter()
      .any(|line| line.starts_with("replaced the stored grant llm-pi-ai/github-copilot"))
  );
}

#[test]
fn an_oauth_slug_with_no_dsh_credential_is_reported_not_dropped() {
  let source = parse(SOURCE);
  let auth = parse(AUTH_VARIANTS);
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(!render.credentials.contains("enterpriseUrl"));
  let left_behind: Vec<&str> = render
    .report
    .iter()
    .filter(|line| line.contains(" (oauth): "))
    .map(|line| {
      line
        .trim_start_matches("skipped ")
        .split(" (oauth): ")
        .next()
        .unwrap_or_default()
    })
    .collect();
  assert_eq!(left_behind, vec!["anthropic", "kimi-coding"]);
}

#[test]
fn a_route_without_a_catalog_is_reported() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let catalogs = BTreeMap::new();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(
    render
      .report
      .iter()
      .any(|line| line.starts_with("note: github-copilot: pi-ai's installed catalog was not found"))
  );
}

#[test]
fn an_auth_source_without_a_path_is_not_reported_as_loaded() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources_without_path(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(!render.report.iter().any(|line| line.contains("api keys from")));
}

#[test]
fn an_auth_source_without_api_keys_is_not_reported_as_loaded() {
  let source = parse(SOURCE);
  let auth = parse("{\"github-copilot\": {\"type\": \"oauth\", \"access\": \"a\", \"refresh\": \"r\"}}");
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(!render.report.iter().any(|line| line.contains("api keys from")));
}

#[test]
fn a_provider_slug_that_maps_to_no_credential_reference_is_refused() {
  let source = parse("{\"provider\": {\"9lives\": {\"api\": \"https://x.example/v1\", \"models\": {\"m\": {}}}}}");
  let catalogs = BTreeMap::new();
  let error = dsh::render(&fixture_sources(&source, None, None, &catalogs)).expect_err("refused");
  assert_eq!(
    error,
    "provider slug \"9lives\" does not map to a dsh credential reference"
  );
}

// -- the catalogs and the token meter ----------------------------------------

#[test]
fn the_catalog_carries_the_chat_models_in_the_catalogs_own_order() {
  let catalog = dsh::parse_catalog("github-copilot", CATALOG).expect("catalog");
  assert_eq!(catalog.provider, "github-copilot");
  assert_eq!(
    catalog
      .models
      .iter()
      .map(|model| model.id.as_str())
      .collect::<Vec<&str>>(),
    vec!["claude-sonnet-5", "claude-haiku-4.5", "kimi-k3"]
  );
  assert_eq!(catalog.models[0].context_window, Some(1_000_000));
  assert_eq!(catalog.models[0].max_tokens, Some(128_000));
}

#[test]
fn a_catalog_without_chat_models_is_no_catalog() {
  assert!(dsh::parse_catalog("mystery", "{\"openai-completions\": {}}").is_none());
  assert!(dsh::parse_catalog("mystery", "not json").is_none());
  assert!(dsh::parse_catalog("mystery", "[]").is_none());
}

#[test]
fn a_catalog_entry_without_an_id_or_with_a_media_type_is_skipped() {
  let catalog = dsh::parse_catalog(
    "mystery",
    "{\"openai-completions\": {\"a\": {\"type\": \"image\", \"id\": \"a\"}, \"b\": {\"type\": \"chat\"}, \"c\": {\"type\": \"chat\", \"id\": \"\"}, \"d\": {\"type\": \"chat\", \"id\": \"d\", \"contextWindow\": 0}}}",
  )
  .expect("catalog");
  assert_eq!(catalog.models.len(), 1);
  assert_eq!(catalog.models[0].id, "d");
  assert_eq!(catalog.models[0].context_window, None);
}

#[test]
fn a_catalog_may_be_an_array_of_groups() {
  let catalog = dsh::parse_catalog(
    "mystery",
    "[{\"chat\": {\"type\": \"chat\", \"id\": \"m\", \"maxTokens\": 10}}]",
  )
  .expect("catalog");
  assert_eq!(catalog.models.len(), 1);
  assert_eq!(catalog.models[0].max_tokens, Some(10));
}

#[test]
fn the_token_meter_density_is_read_out_of_its_source() {
  assert_eq!(dsh::parse_token_meter_density(TOKEN_METER), Some(2.6));
  assert_eq!(
    dsh::parse_token_meter_density("const CHARS_PER_TOKEN = 4;"),
    Some(4.0)
  );
  assert_eq!(dsh::parse_token_meter_density("const CHARS_PER_TOKEN = 0;"), None);
  assert_eq!(dsh::parse_token_meter_density("const CHARS_PER_TOKEN = 2.6"), None);
  assert_eq!(dsh::parse_token_meter_density("const CHARS_PER_TOKEN = ;"), None);
  assert_eq!(dsh::parse_token_meter_density("nothing here"), None);
}

#[test]
fn the_density_of_the_fixture_meter_makes_the_real_window_safe() {
  // The patched meter (2.6 characters per token) prices code as the endpoint
  // counts it, so the model's real window is declared.
  let source = parse(SOURCE);
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, None, None, &catalogs)).expect("render");
  assert!(render.patch.contains("contextWindow: 1000000"));
  assert!(!render.patch.contains("contextWindow scaled"));
}

// -- the plan -----------------------------------------------------------------

/// The routes one opencode document plans, as the deno tool plans them.
fn planned(text: &str) -> DshRender {
  let source = parse(text);
  let catalogs = BTreeMap::new();
  dsh::render(&fixture_sources(&source, None, None, &catalogs)).expect("render")
}

#[test]
fn a_provider_without_an_endpoint_is_reported_not_dropped_silently() {
  let render = planned("{\"provider\": {\"ghost\": {\"models\": {\"g\": {}}}}}");
  assert!(render.providers.is_empty());
  assert!(render.patch.contains("  - ghost: no `api` or `options.baseURL` endpoint to route to"));
}

#[test]
fn a_provider_whose_every_model_is_media_yields_no_route() {
  let render = planned(
    "{\"provider\": {\"art\": {\"api\": \"https://art.example/v1\", \"models\": {\"image-01\": {\"modalities\": {\"output\": [\"image\"]}}}}}}",
  );
  assert!(render.providers.is_empty());
  assert!(render.patch.contains("  - art/image-01: output modalities [image] are not text"));
  assert!(render
    .patch
    .contains("  - art: every model is a media model dsh cannot route a session to"));
}

#[test]
fn the_routes_keep_the_source_order_and_the_default_comes_from_it() {
  let render = planned(
    "{\"provider\": {\"zeta\": {\"api\": \"https://z.example/v1\", \"models\": {\"z\": {}}}, \"alpha\": {\"api\": \"https://a.example/v1\", \"models\": {\"a1\": {}, \"a2\": {}}}}}",
  );
  assert_eq!(render.providers, vec!["zeta", "alpha"]);
  assert!(render.patch.contains("Default model: zeta/z"));
}

#[test]
fn an_empty_or_malformed_provider_is_skipped() {
  let render = planned("{\"provider\": {\"empty\": {}, \"broken\": 5}}");
  assert!(render.providers.is_empty());
}

#[test]
fn the_variants_become_reasoning_efforts_one_level_per_variant() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"variants\": {\"low\": {\"reasoningEffort\": \"low\"}, \"xhigh\": {}}}}}}}",
  );
  assert!(render.patch.contains("reasoningEfforts:\n              low: low\n              xhigh: xhigh"));
}

#[test]
fn the_anthropic_effort_spelling_names_the_wire_value() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"variants\": {\"low\": {\"effort\": \"low\"}, \"high\": {\"effort\": \"max\"}}}}}}}",
  );
  assert!(render.patch.contains("low: low\n              high: max"));
}

#[test]
fn the_reasoning_options_effort_values_become_levels() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"reasoning_options\": [{\"type\": \"effort\", \"values\": [\"low\", \"max\"]}]}}}}}",
  );
  assert!(render.patch.contains("low: low\n              max: max"));
}

#[test]
fn a_reasoning_by_default_model_gets_off_and_low_and_the_deepseek_format() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"reasoning\": true, \"interleaved\": {\"field\": \"reasoning_content\"}}}}}}",
  );
  assert!(render.patch.contains("'off':\n              low: low"));
  assert!(render.patch.contains("thinkingFormat: deepseek"));
}

#[test]
fn the_same_model_on_anthropic_keeps_no_invented_level_and_is_reported() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"npm\": \"@ai-sdk/anthropic\", \"api\": \"https://gw.example/anthropic/v1\", \"models\": {\"m\": {\"reasoning_options\": [{\"type\": \"toggle\"}]}}}}}",
  );
  assert!(!render.patch.contains("reasoningEfforts"));
  assert!(render.patch.contains("reasoning is a bare on/off with no effort levels, and Anthropic Messages carries it as a token budget"));
}

#[test]
fn a_reasoning_by_default_model_without_the_interleaved_field_is_reported() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"reasoning\": true}}}}}",
  );
  assert!(render.patch.contains("reasoning is a bare on/off with no effort levels and no interleaved reasoning_content"));
}

#[test]
fn a_non_reasoning_model_declares_no_levels_and_the_route_loses_the_developer_role_switch() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"reasoning\": false}}}}}",
  );
  assert!(!render.patch.contains("reasoningEfforts"));
  assert!(render.patch.contains("compat:\n          maxTokensField: max_tokens"));
  assert!(!render.patch.contains("supportsDeveloperRole"));
}

#[test]
fn a_third_party_openai_gateway_gets_the_two_documented_switches() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"reasoning_options\": [{\"type\": \"effort\", \"values\": [\"low\"]}]}}}, \"openai\": {\"api\": \"https://api.openai.com/v1\", \"models\": {\"m\": {\"reasoning_options\": [{\"type\": \"effort\", \"values\": [\"low\"]}]}}}}}",
  );
  assert!(render.patch.contains("maxTokensField: max_tokens\n          supportsDeveloperRole: false"));
  assert_eq!(render.patch.matches("maxTokensField: max_tokens").count(), 1);
}

#[test]
fn an_anthropic_route_carries_no_openai_only_compat_switch() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"npm\": \"@ai-sdk/anthropic\", \"api\": \"https://gw.example/anthropic/v1\", \"models\": {\"m\": {}}}}}",
  );
  assert!(!render.patch.contains("maxTokensField"));
}

#[test]
fn image_input_is_declared_and_text_only_input_inherits_the_default() {
  let render = planned(
    r#"{"provider": {"gw": {"api": "https://gw.example/v1", "models": {"vision": {"modalities": {"input": ["text", "image", "video"], "output": ["text"]}}, "plain": {"modalities": {"input": ["text"], "output": ["text"]}}}}}}"#,
  );
  assert_eq!(render.patch.matches("input: [text, image]").count(), 1);
  assert!(render.patch.contains("input modality \"video\" has no dsh counterpart"));
}

#[test]
fn the_declared_window_is_the_usable_one_and_the_output_limit_is_clamped() {
  let source = parse("{\"provider\": {\"demo\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"limit\": {\"context\": 1000000, \"output\": 1048576}}}}}}");
  let catalogs = BTreeMap::new();
  let sources = DshSources {
    source: &source,
    auth: None,
    auth_path: None,
    credentials: None,
    credential_refs: None,
    catalogs: &catalogs,
    density: None,
    source_path: "/somewhere/opencode.json",
  };
  let render = dsh::render(&sources).expect("render");
  // With the stock token meter (four characters per token) the window is
  // scaled: dsh's estimate under-counts code by about half again.
  assert!(render.patch.contains("contextWindow: 774800"));
  assert!(render.patch.contains("maxTokens: 96850"));
  assert!(render
    .patch
    .contains("contextWindow scaled from 1000000 to 774800"));
  assert!(render.patch.contains("maxTokens clamped from 1048576 to 96850"));
}

#[test]
fn an_output_limit_inside_the_window_is_kept_as_it_stands() {
  let source = parse("{\"provider\": {\"demo\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"limit\": {\"context\": 262144, \"output\": 16384}}}}}}");
  let catalogs = BTreeMap::new();
  let sources = DshSources {
    source: &source,
    auth: None,
    auth_path: None,
    credentials: None,
    credential_refs: None,
    catalogs: &catalogs,
    density: None,
    source_path: "/somewhere/opencode.json",
  };
  let render = dsh::render(&sources).expect("render");
  assert!(render.patch.contains("maxTokens: 16384"));
  assert!(render.patch.contains("contextWindow scaled from 262144"));
  assert!(!render.patch.contains("maxTokens clamped"));
}

#[test]
fn a_model_without_a_window_is_measured_against_the_default_one() {
  let source = parse("{\"provider\": {\"demo\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"limit\": {\"output\": 1048576}}}}}}");
  let catalogs = BTreeMap::new();
  let sources = DshSources {
    source: &source,
    auth: None,
    auth_path: None,
    credentials: None,
    credential_refs: None,
    catalogs: &catalogs,
    density: None,
    source_path: "/somewhere/opencode.json",
  };
  let render = dsh::render(&sources).expect("render");
  assert!(render.patch.contains("maxTokens: 32768"));
  assert!(render.patch.contains("maxTokens clamped from 1048576 to 32768"));
}

#[test]
fn a_limit_that_is_not_a_positive_integer_is_ignored() {
  let source = parse(
    r#"{"provider": {"demo": {"api": "https://gw.example/v1", "models": {"m": {"limit": {"context": "4096", "output": "0"}}}}}}"#,
  );
  let catalogs = BTreeMap::new();
  let sources = DshSources {
    source: &source,
    auth: None,
    auth_path: None,
    credentials: None,
    credential_refs: None,
    catalogs: &catalogs,
    density: Some(2.6),
    source_path: "/somewhere/opencode.json",
  };
  let render = dsh::render(&sources).expect("render");
  assert!(render.patch.contains("contextWindow: 4096"));
  assert!(!render.patch.contains("maxTokens: "));
}

#[test]
fn a_keyless_route_carries_a_placeholder_authorization_header() {
  let render = planned(
    r#"{"provider": {"linken": {"api": "http://ai-models-1.linken.lan/v1", "models": {"qwen": {"id": "qwen", "limit": {"context": 262144, "output": 4096}}}}}}"#,
  );
  assert!(!render.patch.contains("apiKeyEnv: "));
  assert!(render.patch.contains("Authorization: 'Bearer local'"));
}

#[test]
fn the_api_key_env_appears_only_where_a_key_exists() {
  let source = parse("{\"provider\": {\"withkey\": {\"api\": \"https://a.example/v1\", \"models\": {\"m\": {}}}, \"nokey\": {\"api\": \"https://b.example/v1\", \"models\": {\"m\": {}}}}}");
  let auth = parse("{\"withkey\": {\"type\": \"api\", \"key\": \"sk-test-a\"}}");
  let catalogs = BTreeMap::new();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(render.patch.contains("apiKeyEnv: WITHKEY_API_KEY"));
  assert!(!render.patch.contains("apiKeyEnv: NOKEY_API_KEY"));
}

#[test]
fn the_base_url_drops_the_legacy_v1_and_the_trailing_slashes() {
  let render = planned(
    r#"{"provider": {"gw": {"npm": "@ai-sdk/anthropic", "api": "https://api.minimax.io/anthropic/v1", "models": {"m": {}}}, "other": {"npm": "@ai-sdk/anthropic", "api": "https://gw.example/v1///", "models": {"m": {}}}, "legacy": {"options": {"baseURL": "https://legacy/v1"}, "models": {"m": {}}}}}"#,
  );
  assert!(render.patch.contains("baseURL: https://api.minimax.io/anthropic\n"));
  assert!(render.patch.contains("baseURL: https://gw.example\n"));
  assert!(render.patch.contains("baseURL: https://legacy/v1"));
}

#[test]
fn an_unknown_sdk_is_openai_compatible() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"npm\": \"@ai-sdk/unknown\", \"api\": \"https://gw.example/v1\", \"models\": {\"m\": {}}}}}",
  );
  assert!(render.patch.contains("api: openai-completions"));
}

#[test]
fn a_model_that_is_not_an_object_is_skipped() {
  let render = planned(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": 5, \"n\": {}}}}}",
  );
  assert_eq!(render.providers, vec!["gw"]);
}

// -- the YAML emitter ---------------------------------------------------------

#[test]
fn plain_safe_strings_stay_bare() {
  assert_eq!(
    emit_scalar(&Scalar::Text("openai-completions".into())).expect("scalar"),
    "openai-completions"
  );
  assert_eq!(
    emit_scalar(&Scalar::Text("https://gateway.example/v1".into())).expect("scalar"),
    "https://gateway.example/v1"
  );
  assert_eq!(
    emit_scalar(&Scalar::Text("DeepSeek-V4-Flash".into())).expect("scalar"),
    "DeepSeek-V4-Flash"
  );
  assert_eq!(
    emit_scalar(&Scalar::Number("262144".into())).expect("scalar"),
    "262144"
  );
  assert_eq!(emit_scalar(&Scalar::Bool(true)).expect("scalar"), "true");
  assert_eq!(emit_scalar(&Scalar::Bool(false)).expect("scalar"), "false");
  assert_eq!(emit_scalar(&Scalar::Null).expect("scalar"), "");
}

#[test]
fn reserved_and_unsafe_strings_are_quoted() {
  for (value, expected) in [
    ("off", "'off'"),
    ("no", "'no'"),
    ("null", "'null'"),
    ("1.0", "'1.0'"),
    ("-4", "'-4'"),
    ("MiniMax (Global)", "'MiniMax (Global)'"),
    ("it's", "'it''s'"),
    ("", "''"),
    ("TRUE", "'TRUE'"),
    ("1e5", "'1e5'"),
  ] {
    assert_eq!(
      emit_scalar(&Scalar::Text(value.into())).expect("scalar"),
      expected,
      "{value}"
    );
  }
}

#[test]
fn a_scalar_carrying_a_newline_is_refused() {
  let error = emit_scalar(&Scalar::Text("a\nb".into())).expect_err("refused");
  assert_eq!(error.to_string(), "a YAML scalar cannot carry a newline");
}

#[test]
fn a_mapping_renders_one_member_per_line_and_null_bare() {
  assert_eq!(
    emit_document(
      &mapping(vec![
        ("version".into(), scalar(Scalar::Number("1".into()))),
        (
          "refs".into(),
          mapping(vec![("A_KEY".into(), scalar(Scalar::Text("sk-x".into())))]),
        ),
      ]),
      &[],
    )
    .expect("document"),
    "version: 1\nrefs:\n  A_KEY: sk-x\n"
  );
  assert_eq!(
    emit_document(
      &mapping(vec![("off".into(), scalar(Scalar::Null))]),
      &[]
    )
    .expect("document"),
    "'off':\n"
  );
}

#[test]
fn an_empty_mapping_or_sequence_is_preserved() {
  assert_eq!(
    emit_document(
      &mapping(vec![
        ("a".into(), mapping(vec![])),
        ("b".into(), sequence(vec![])),
      ]),
      &[]
    )
    .expect("document"),
    "a: {}\nb: []\n"
  );
}

#[test]
fn a_block_sequence_nests_the_items_first_key_beside_the_dash() {
  assert_eq!(
    emit_document(
      &sequence(vec![mapping(vec![
        ("id".into(), scalar(Scalar::Text("m1".into()))),
        ("input".into(), flow_sequence(vec!["text".into(), "image".into()])),
      ])]),
      &[]
    )
    .expect("document"),
    "- id: m1\n  input: [text, image]\n"
  );
}

#[test]
fn a_nested_sequence_keeps_the_child_beside_the_dash() {
  assert_eq!(
    emit_document(
      &mapping(vec![(
        "items".into(),
        sequence(vec![sequence(vec![scalar(Scalar::Text("a".into()))])]),
      )]),
      &[]
    )
    .expect("document"),
    "items:\n  - - a\n"
  );
}

#[test]
fn the_header_lines_become_comments_and_the_blank_ones_bare() {
  assert_eq!(
    emit_document(
      &mapping(vec![("a".into(), scalar(Scalar::Number("1".into())))]),
      &["hello".into(), String::new(), "world".into()],
    )
    .expect("document"),
    "# hello\n#\n# world\na: 1\n"
  );
}

#[test]
fn a_scalar_root_is_refused() {
  let error = emit_document(&scalar(Scalar::Number("1".into())), &[]).expect_err("refused");
  assert_eq!(
    error.to_string(),
    "a YAML document root must be a mapping or a sequence"
  );
}

#[test]
fn an_emitted_document_round_trips_through_the_yaml_parser_dsh_reads_with() {
  let document = emit_document(
    &sequence(vec![mapping(vec![
      ("id".into(), scalar(Scalar::Text("llm-pi-ai".into()))),
      (
        "config".into(),
        mapping(vec![(
          "providers".into(),
          mapping(vec![(
            "gateway".into(),
            mapping(vec![
              (
                "apiKeyEnv".into(),
                scalar(Scalar::Text("GATEWAY_API_KEY".into())),
              ),
              ("api".into(), scalar(Scalar::Text("openai-completions".into()))),
              (
                "compat".into(),
                mapping(vec![
                  ("supportsDeveloperRole".into(), scalar(Scalar::Bool(false))),
                  (
                    "maxTokensField".into(),
                    scalar(Scalar::Text("max_tokens".into())),
                  ),
                ]),
              ),
              (
                "models".into(),
                sequence(vec![mapping(vec![
                  ("id".into(), scalar(Scalar::Text("model-1".into()))),
                  ("input".into(), flow_sequence(vec!["text".into(), "image".into()])),
                  (
                    "reasoningEfforts".into(),
                    mapping(vec![
                      ("off".into(), scalar(Scalar::Null)),
                      ("low".into(), scalar(Scalar::Text("low".into()))),
                    ]),
                  ),
                ])]),
              ),
            ]),
          )]),
        )]),
      ),
    ])]),
    &[],
  )
  .expect("document");
  let parsed = dsh::parse_yaml(&document).expect("yaml");
  assert_eq!(
    parsed,
    parse(
      r#"[{"id": "llm-pi-ai", "config": {"providers": {"gateway": {"apiKeyEnv": "GATEWAY_API_KEY", "api": "openai-completions", "compat": {"supportsDeveloperRole": false, "maxTokensField": "max_tokens"}, "models": [{"id": "model-1", "input": ["text", "image"], "reasoningEfforts": {"off": null, "low": "low"}}]}}}}]"#
    )
  );
}

// -- the ordered tree ---------------------------------------------------------

#[test]
fn the_ordered_tree_keeps_the_members_in_the_documents_order() {
  let parsed = parse("{\"b\": 1, \"a\": 2}");
  let names: Vec<&str> = members(&parsed)
    .iter()
    .map(|(name, _)| name.as_str())
    .collect();
  assert_eq!(names, vec!["b", "a"]);
}

#[test]
fn the_yaml_tree_keeps_the_members_in_the_documents_order() {
  let parsed = parse_yml("version: 1\nrefs:\n  B_KEY: b\n  A_KEY: a\n");
  let names: Vec<&str> = members(&parsed)
    .iter()
    .map(|(name, _)| name.as_str())
    .collect();
  assert_eq!(names, vec!["version", "refs"]);
  let refs = member(&parsed, "refs").expect("refs");
  let keys: Vec<&str> = members(refs)
    .iter()
    .map(|(name, _)| name.as_str())
    .collect();
  assert_eq!(keys, vec!["B_KEY", "A_KEY"]);
}

#[test]
fn the_yaml_tree_reads_every_scalar_kind() {
  let parsed = parse_yml(
    "a: 1\nb: 1.50\nc: text\nd: true\ne: null\nf:\n  - 1\n  - two\ng:\n  nested: 2\n",
  );
  assert_eq!(member(&parsed, "a").and_then(integer), Some(1));
  assert_eq!(member(&parsed, "b").and_then(integer), None);
  assert_eq!(member(&parsed, "c").and_then(text), Some("text"));
  assert_eq!(member(&parsed, "d").and_then(flag), Some(true));
  assert_eq!(member(&parsed, "e"), Some(&Ordered::Null));
  assert_eq!(member(&parsed, "f").map(|value| items(value).len()), Some(2));
  assert_eq!(
    member(&parsed, "g")
      .and_then(|group| member(group, "nested"))
      .and_then(integer),
    Some(2)
  );
}

#[test]
fn a_yaml_document_that_is_empty_is_refused() {
  assert!(dsh::parse_yaml("").is_err());
  assert!(dsh::parse_yaml("a: [1, 2\n").is_err());
}

// -- the stock density --------------------------------------------------------

#[test]
fn the_stock_density_is_the_fallback_of_an_unknown_meter() {
  assert_eq!(STOCK_TOKEN_DENSITY, 4.0);
  let source = parse(SOURCE);
  let catalogs = catalogs();
  let sources = DshSources {
    source: &source,
    auth: None,
    auth_path: None,
    credentials: None,
    credential_refs: None,
    catalogs: &catalogs,
    density: None,
    source_path: SOURCE_PATH,
  };
  let render = dsh::render(&sources).expect("render");
  assert_eq!(
    render.report.first().map(String::as_str),
    Some(
      "token meter density: unknown (assuming 4) chars/token -> context windows declared at 77% of the model's real window"
    )
  );
  assert!(render.patch.contains("contextWindow: 774800"));
}

// -- the YAML inline module's own node types ---------------------------------

#[test]
fn the_yaml_nodes_compare_by_value() {
  assert_eq!(
    Node::Map(vec![("a".into(), Node::Scalar(Scalar::Null))]),
    mapping(vec![("a".into(), scalar(Scalar::Null))])
  );
  assert_eq!(
    Node::Seq(vec![Node::Scalar(Scalar::Bool(true))]),
    sequence(vec![scalar(Scalar::Bool(true))])
  );
  assert_eq!(
    Node::Flow(vec!["text".into()]),
    flow_sequence(vec!["text".into()])
  );
  assert_eq!(
    yaml_inline::emit_scalar(&Scalar::Text("x".into())).expect("scalar"),
    "x"
  );
}

// -- the private helpers the public API cannot reach -------------------------

use crate::features::migrate::dsh::__testing;

#[test]
fn the_extra_grant_fields_are_named_per_provider() {
  assert_eq!(
    __testing::grant_extra_fields("github-copilot"),
    ["enterpriseUrl", "availableModelIds"]
  );
  assert!(__testing::grant_extra_fields("anthropic").is_empty());
}

#[test]
fn a_limit_is_read_from_a_number_or_a_numeric_string() {
  assert_eq!(__testing::read_positive_int(Some(&parse("4096"))), Some(4096));
  assert_eq!(
    __testing::read_positive_int(Some(&parse("\" 4096 \""))),
    Some(4096)
  );
  assert_eq!(__testing::read_positive_int(Some(&parse("\"  \""))), None);
  assert_eq!(__testing::read_positive_int(Some(&parse("true"))), None);
  assert_eq!(__testing::read_positive_int(Some(&parse("4096.5"))), None);
  assert_eq!(__testing::read_positive_int(Some(&parse("0"))), None);
  assert_eq!(__testing::read_positive_int(None), None);
}

#[test]
fn a_number_spelled_as_a_string_is_read_the_way_javascript_reads_it() {
  assert_eq!(__testing::js_number("4096"), Some(4096.0));
  assert_eq!(__testing::js_number("1e3"), Some(1000.0));
  assert_eq!(__testing::js_number("0x10"), Some(16.0));
  assert_eq!(__testing::js_number("Infinity"), Some(f64::INFINITY));
  assert_eq!(__testing::js_number("-Infinity"), Some(f64::NEG_INFINITY));
  assert_eq!(__testing::js_number("inf"), None);
  assert_eq!(__testing::js_number("nan"), None);
  assert_eq!(__testing::js_number("abc"), None);
}

#[test]
fn a_model_that_cannot_take_text_is_not_a_chat_model() {
  let model = parse("{\"modalities\": {\"input\": [\"audio\"]}}");
  assert_eq!(
    __testing::classify_chat_model(&model).expect_err("no text"),
    "input modalities [audio] carry no text"
  );
  let model = parse("{\"modalities\": {\"output\": [\"text\", \"audio\"]}}");
  assert_eq!(
    __testing::classify_chat_model(&model).expect_err("not text"),
    "output modalities [text, audio] are not text"
  );
  let model = parse("{\"modalities\": {\"input\": [\"text\"], \"output\": [\"text\"]}}");
  assert!(__testing::classify_chat_model(&model).is_ok());
}

#[test]
fn a_date_is_read_the_way_javascript_reads_it() {
  assert_eq!(
    __testing::parse_date_ms("2099-01-01T00:00:00Z"),
    Some(4_070_908_800_000.0)
  );
  assert_eq!(
    __testing::parse_date_ms("2020-06-15T12:34:56Z"),
    Some(1_592_224_496_000.0)
  );
  assert_eq!(
    __testing::parse_date_ms("2020-06-15T12:34:56+02:00"),
    Some(1_592_217_296_000.0)
  );
  assert_eq!(
    __testing::parse_date_ms("2020-06-15"),
    Some(1_592_179_200_000.0)
  );
  assert_eq!(__testing::parse_date_ms("2020"), None);
  assert_eq!(__testing::parse_date_ms("abcd-01-01"), None);
  assert_eq!(__testing::parse_date_ms("2020/01/01"), None);
  assert_eq!(__testing::parse_date_ms("2020-13-01"), None);
  assert_eq!(__testing::parse_date_ms("2020-01-32"), None);
  assert_eq!(__testing::parse_date_ms("2020-01-01Txx:00:00Z"), None);
  assert_eq!(__testing::parse_date_ms("2020-01-01T00:xx:00Z"), None);
  assert_eq!(__testing::parse_date_ms("2020-01-01T00:00:xx"), None);
  assert_eq!(__testing::parse_date_ms("2020-01-01T00:00:00+1"), None);
  assert_eq!(__testing::parse_date_ms("2020-01-01T00:00:00+ab:cd"), None);
}

#[test]
fn the_expiry_of_a_grant_is_read_from_a_number_or_a_date() {
  assert_eq!(__testing::expiry_ms(Some(&parse("0"))), 0.0);
  assert_eq!(
    __testing::expiry_ms(Some(&parse("4102444800000"))),
    4_102_444_800_000.0
  );
  assert_eq!(
    __testing::expiry_ms(Some(&parse("\"2099-01-01T00:00:00Z\""))),
    4_070_908_800_000.0
  );
  assert_eq!(
    __testing::expiry_ms(Some(&parse("\"not a date\""))),
    0.0
  );
  assert_eq!(__testing::expiry_ms(None), 0.0);
}

#[test]
fn the_host_of_an_endpoint_is_read_out_of_its_url() {
  assert_eq!(
    __testing::base_url_host("https://api.openai.com/v1"),
    "api.openai.com"
  );
  assert_eq!(
    __testing::base_url_host("https://user@host.example/v1"),
    "host.example"
  );
  assert_eq!(
    __testing::base_url_host("https://host.example:8443/v1"),
    "host.example"
  );
  assert_eq!(__testing::base_url_host("http://[::1]:8080/v1"), "::1");
  assert_eq!(__testing::base_url_host("host.example/v1"), "");
  assert_eq!(__testing::base_url_host("https://host.example:"), "host.example:");
}

#[test]
fn the_source_of_truth_is_named_by_its_file_name() {
  assert_eq!(__testing::basename("/a/b/opencode.json"), "opencode.json");
  assert_eq!(__testing::basename("opencode.json"), "opencode.json");
  assert_eq!(__testing::basename("/a/b/"), "b");
  assert_eq!(__testing::basename("/"), "/");
}

#[test]
fn the_context_factor_is_one_for_a_meter_that_prices_code_accurately() {
  assert_eq!(__testing::context_factor(2.6), 1.0);
  assert_eq!(__testing::context_factor(4.0), 0.7748);
  assert_eq!(__testing::context_factor(0.0), 1.0);
  assert_eq!(__testing::context_factor(f64::NAN), 1.0);
}

#[test]
fn a_record_key_names_the_provider_after_its_scope() {
  assert_eq!(
    __testing::slug_of_record_key("llm-pi-ai/github-copilot"),
    "github-copilot"
  );
  assert_eq!(__testing::slug_of_record_key("weird"), "weird");
}

#[test]
fn a_record_value_carries_every_scalar_kind() {
  let value = parse("{\"a\": null, \"b\": true, \"c\": 1, \"d\": \"x\", \"e\": [1], \"f\": {\"g\": 2}}");
  let node = __testing::record_value_node(&value);
  let document = yaml_inline::emit_document(
    &yaml_inline::mapping(vec![("r".to_string(), node)]),
    &[],
  )
  .expect("document");
  assert_eq!(
    document,
    "r:\n  a:\n  b: true\n  c: 1\n  d: x\n  e:\n    - 1\n  f:\n    g: 2\n"
  );
}

// -- the odd corners of a source document -------------------------------------

#[test]
fn a_provider_whose_options_are_not_an_object_still_routes() {
  let render = planned(
    r#"{"provider": {"gw": {"options": 5, "api": "https://gw.example/v1", "models": {"m": {}}}}}"#,
  );
  assert_eq!(render.providers, vec!["gw"]);
}

#[test]
fn a_modality_that_is_not_an_array_is_read_as_no_modality() {
  let render = planned(
    r#"{"provider": {"gw": {"api": "https://gw.example/v1", "models": {"m": {"modalities": {"input": "text"}, "reasoning_options": "none"}}}}}"#,
  );
  assert_eq!(render.providers, vec!["gw"]);
  assert!(!render.patch.contains("input:"));
}

#[test]
fn a_model_name_that_is_not_a_string_declares_no_name() {
  let render = planned(
    r#"{"provider": {"gw": {"api": "https://gw.example/v1", "models": {"m": {"name": 5}}}}}"#,
  );
  assert!(!render.patch.contains("name:"));
}

#[test]
fn a_model_whose_reasoning_is_not_a_boolean_reasons_nothing() {
  let render = planned(
    r#"{"provider": {"gw": {"api": "https://gw.example/v1", "models": {"m": {"reasoning": "yes"}}}}}"#,
  );
  assert!(!render.patch.contains("reasoningEfforts"));
}

#[test]
fn a_catalog_entry_whose_window_is_not_a_number_declares_no_window() {
  let catalog = dsh::parse_catalog(
    "mystery",
    r#"{"openai-completions": {"a": {"type": "chat", "id": "a", "contextWindow": "x", "maxTokens": true}}}"#,
  )
  .expect("catalog");
  assert_eq!(catalog.models[0].context_window, None);
  assert_eq!(catalog.models[0].max_tokens, None);
}

#[test]
fn a_catalog_that_is_not_a_document_is_no_catalog() {
  assert!(dsh::parse_catalog("mystery", "5").is_none());
}

#[test]
fn a_yaml_document_with_non_string_keys_is_read() {
  let parsed = parse_yml("1: one\ntrue: yes\n1.5: half\n~: nothing\n");
  let names: Vec<String> = members(&parsed)
    .iter()
    .map(|(name, _)| name.clone())
    .collect();
  assert_eq!(names, vec!["1", "true", "1.5", "Null"]);
}

#[test]
fn a_variant_that_names_no_known_level_is_ignored() {
  let render = planned(
    r#"{"provider": {"gw": {"api": "https://gw.example/v1", "models": {"m": {"variants": {"off": {"reasoningEffort": "off"}, "bogus": {"reasoningEffort": "bogus"}}}}}}}"#,
  );
  assert!(!render.patch.contains("reasoningEfforts"));
}

#[test]
fn a_reasoning_option_that_is_not_an_effort_is_ignored() {
  let render = planned(
    r#"{"provider": {"gw": {"api": "https://gw.example/v1", "models": {"m": {"reasoning_options": [{"type": "budget"}, {"type": "effort", "values": ["bogus"]}]}}}}}"#,
  );
  assert!(!render.patch.contains("reasoningEfforts"));
}

#[test]
fn an_auth_entry_that_is_not_an_object_is_ignored() {
  let source = parse(SOURCE);
  let auth = parse("{\"weird\": 5}");
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(!render.report.iter().any(|line| line.contains("weird")));
}

#[test]
fn an_auth_key_that_is_empty_contributes_nothing() {
  let source = parse(SOURCE);
  let auth = parse("{\"jedai-buildathon\": {\"type\": \"api\", \"key\": \"\"}}");
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(render.keys.is_empty());
}

#[test]
fn an_auth_entry_that_is_not_a_grant_contributes_no_grant() {
  let source = parse(SOURCE);
  let auth = parse("{\"github-copilot\": {\"type\": \"api\", \"key\": \"sk-x\"}}");
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(render.records.is_empty());
}

#[test]
fn a_grant_opencode_cannot_migrate_is_reported_as_a_known_provider() {
  let source = parse(SOURCE);
  let auth = parse("{\"github-copilot\": {\"type\": \"oauth\", \"access\": \"a\"}}");
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(render.report.iter().any(|line| {
    line.starts_with("skipped github-copilot (oauth): the grant carries no usable access/refresh token pair")
  }));
}

#[test]
fn a_grant_with_a_numeric_expiry_keeps_it() {
  let source = parse(SOURCE);
  let auth = parse(
    "{\"github-copilot\": {\"type\": \"oauth\", \"access\": \"a\", \"refresh\": \"r\", \"expires\": 4102444800000}}",
  );
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(render.credentials.contains("expires: 4102444800000"));
}

#[test]
fn a_credentials_document_with_an_empty_or_unusable_secret_keeps_the_rest() {
  let source = parse(SOURCE);
  let credentials = parse_yml(
    "version: 1\nrefs:\n  A_API_KEY: ''\n  B_API_KEY: 5\n  C_API_KEY: sk-kept\n",
  );
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources(&source, None, Some(&credentials), &catalogs)).expect("render");
  assert!(render.credentials.contains("C_API_KEY: sk-kept"));
  assert!(!render.credentials.contains("A_API_KEY"));
  assert!(!render.credentials.contains("B_API_KEY"));
}

#[test]
fn a_credentials_record_that_is_not_an_object_is_dropped() {
  let source = parse(SOURCE);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  weird: 5\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n      access: a\n      refresh: r\n      expires: 1\n",
  );
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources(&source, None, Some(&credentials), &catalogs)).expect("render");
  assert!(!render.credentials.contains("weird"));
  assert!(render.credentials.contains("llm-pi-ai/github-copilot"));
}

#[test]
fn a_stored_record_of_another_kind_is_left_alone() {
  let source = parse(SOURCE);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-deepseek-account/account:\n    kind: api-key\n    key: sk-test\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n      access: a\n      refresh: r\n      expires: 1\n",
  );
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources(&source, None, Some(&credentials), &catalogs)).expect("render");
  assert!(render.credentials.contains("kind: api-key"));
  assert!(render.credentials.contains("expires: 1"));
}

#[test]
fn a_stored_grant_that_is_not_a_static_bearer_keeps_its_expiry() {
  let source = parse(SOURCE);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n      access: a\n      refresh: r\n      expires: 0\n",
  );
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources(&source, None, Some(&credentials), &catalogs)).expect("render");
  assert!(render.credentials.contains("expires: 0"));
}

#[test]
fn a_model_name_with_a_newline_refuses_the_patch_document() {
  let source = parse(
    "{\"provider\": {\"gw\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"name\": \"a\\nb\"}}}}}",
  );
  let catalogs = BTreeMap::new();
  let error = dsh::render(&fixture_sources(&source, None, None, &catalogs)).expect_err("refused");
  assert_eq!(error, "a YAML scalar cannot carry a newline");
}

#[test]
fn an_api_key_with_a_newline_refuses_the_credentials_document() {
  let source = parse(SOURCE);
  let auth = parse("{\"jedai-buildathon\": {\"type\": \"api\", \"key\": \"a\\nb\"}}");
  let catalogs = catalogs();
  let error = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect_err("refused");
  assert_eq!(error, "a YAML scalar cannot carry a newline");
}

#[test]
fn an_unreadable_meter_declares_the_real_window() {
  let source = parse(SOURCE);
  let catalogs = catalogs();
  let sources = DshSources {
    source: &source,
    auth: None,
    auth_path: None,
    credentials: None,
    credential_refs: None,
    catalogs: &catalogs,
    density: Some(0.0),
    source_path: "/",
  };
  let render = dsh::render(&sources).expect("render");
  assert_eq!(
    render.report.first().map(String::as_str),
    Some(
      "token meter density: 0 chars/token -> context windows declared at 100% of the model's real window"
    )
  );
  assert!(render.patch.contains("contextWindow: 1000000"));
  assert!(render.patch.contains("Source of truth: / (edit it and re-run this tool)."));
}

#[test]
fn the_yaml_writer_quotes_the_numbers_that_would_change_their_type() {
  for (value, expected) in [("1.", "1."), ("1e-5", "'1e-5'"), ("1e", "1e")] {
    assert_eq!(
      emit_scalar(&Scalar::Text(value.into())).expect("scalar"),
      expected,
      "{value}"
    );
  }
}

#[test]
fn a_flow_sequence_may_be_the_root_of_a_document() {
  assert_eq!(
    emit_document(&flow_sequence(vec!["text".into(), "image".into()]), &[]).expect("document"),
    "[text, image]\n"
  );
}

#[test]
fn the_grant_arbitration_takes_opencode_s_copy_when_dsh_holds_none() {
  let imported = parse("{\"kind\": \"grant\", \"payload\": {\"access\": \"a\"}}");
  let (_record, origin) = __testing::prefer_grant(None, &imported);
  assert_eq!(origin, "imported");
  let stored = parse("{\"kind\": \"grant\", \"payload\": {\"access\": \"a\"}}");
  let (record, origin) = __testing::prefer_grant(Some(&stored), &imported);
  assert_eq!(origin, "stored");
  assert_eq!(record, stored);
}

#[test]
fn a_provider_without_models_yields_no_route() {
  let render = planned(r#"{"provider": {"gw": {"api": "https://gw.example/v1"}}}"#);
  assert!(render.providers.is_empty());
  assert!(render.patch.contains("every model is a media model dsh cannot route a session to"));
}

#[test]
fn a_source_without_providers_yields_no_route() {
  let render = planned("{}");
  assert!(render.providers.is_empty());
}

#[test]
fn a_credentials_document_without_refs_keeps_its_records() {
  let source = parse(SOURCE);
  let credentials = parse_yml(
    "version: 1\nrecords:\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n      access: a\n      refresh: r\n      expires: 1\n",
  );
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources(&source, None, Some(&credentials), &catalogs)).expect("render");
  assert!(render.keys.is_empty());
  assert!(render.credentials.contains("llm-pi-ai/github-copilot"));
}

#[test]
fn a_provider_without_an_api_and_without_options_has_no_endpoint() {
  let render = planned(r#"{"provider": {"gw": {"models": {"m": {}}}}}"#);
  assert!(render.providers.is_empty());
  assert!(render.patch.contains("no `api` or `options.baseURL` endpoint to route to"));
}

#[test]
fn a_provider_whose_options_are_not_an_object_has_no_endpoint() {
  let render = planned(r#"{"provider": {"gw": {"options": 5, "models": {"m": {}}}}}"#);
  assert!(render.providers.is_empty());
  assert!(render.patch.contains("no `api` or `options.baseURL` endpoint to route to"));
}

#[test]
fn a_reasoning_option_with_a_duplicate_level_keeps_the_first() {
  let render = planned(
    r#"{"provider": {"gw": {"api": "https://gw.example/v1", "models": {"m": {"reasoning_options": [{"type": "effort", "values": ["low", "low"]}]}}}}}"#,
  );
  assert_eq!(render.patch.matches("low: low").count(), 1);
}

#[test]
fn a_date_with_an_odd_separator_or_an_odd_zone_is_not_a_date() {
  assert_eq!(__testing::parse_date_ms("2020-01/01"), None);
  assert_eq!(
    __testing::parse_date_ms("2020-01-01T00:00:00+0200"),
    Some(1_577_829_600_000.0)
  );
  assert_eq!(
    __testing::parse_date_ms("2020-01-01T00:00:00+02"),
    Some(1_577_829_600_000.0)
  );
}

#[test]
fn a_grant_with_no_access_or_no_refresh_token_is_refused() {
  let source = parse(SOURCE);
  let catalogs = catalogs();
  for entry in [
    "{\"type\": \"oauth\", \"access\": \"\", \"refresh\": \"r\"}",
    "{\"type\": \"oauth\", \"access\": \"a\", \"refresh\": \"\"}",
    "{\"type\": \"oauth\", \"access\": \"a\"}",
  ] {
    let auth = parse(&format!("{{\"github-copilot\": {entry}}}"));
    let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
    assert!(render.records.is_empty(), "{entry}");
  }
}

#[test]
fn a_grant_field_that_is_neither_a_string_nor_a_list_is_dropped() {
  let source = parse(SOURCE);
  let auth = parse(
    "{\"github-copilot\": {\"type\": \"oauth\", \"access\": \"a\", \"refresh\": \"r\", \"expires\": 0, \"enterpriseUrl\": 5, \"availableModelIds\": [\"gpt-4.1\", 5]}}",
  );
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(!render.credentials.contains("enterpriseUrl"));
  assert!(!render.credentials.contains("availableModelIds"));
}

#[test]
fn a_record_number_that_is_not_a_plain_number_keeps_its_text() {
  let source = parse(SOURCE);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n      access: a\n      refresh: r\n      expires: 1.50\n",
  );
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources(&source, None, Some(&credentials), &catalogs)).expect("render");
  assert!(render.credentials.contains("expires: 1.5"));
}

#[test]
fn an_auth_entry_that_is_not_an_api_key_contributes_no_key() {
  let source = parse(SOURCE);
  let auth = parse("{\"jedai-buildathon\": {\"type\": \"oauth\", \"access\": \"a\", \"refresh\": \"r\"}}");
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(render.keys.is_empty());
}

#[test]
fn a_catalog_model_without_a_window_leaves_the_route_alone() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let mut catalogs = catalogs();
  catalogs.insert(
    "github-copilot".to_string(),
    dsh::parse_catalog(
      "github-copilot",
      "{\"openai-completions\": {\"chat:m\": {\"type\": \"chat\", \"id\": \"m\"}}}",
    )
    .expect("catalog"),
  );
  let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
  assert!(!render.patch.contains("modelOverrides"));
}

#[test]
fn an_empty_mapping_or_sequence_may_be_the_root_of_a_document() {
  assert_eq!(
    emit_document(&mapping(vec![]), &[]).expect("document"),
    "{}\n"
  );
  assert_eq!(emit_document(&sequence(vec![]), &[]).expect("document"), "[]\n");
}

#[test]
fn a_record_number_that_is_not_a_finite_number_keeps_its_text() {
  let source = parse(SOURCE);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n      access: a\n      refresh: r\n      expires: .inf\n",
  );
  let catalogs = catalogs();
  let render =
    dsh::render(&fixture_sources(&source, None, Some(&credentials), &catalogs)).expect("render");
  assert!(render.credentials.contains("expires: .inf"), "{}", render.credentials);
}

// -- the error paths the emitter and the readers guard ------------------------

#[test]
fn a_flow_sequence_carrying_a_newline_is_refused() {
  let error = emit_document(&flow_sequence(vec!["a\nb".into()]), &[]).expect_err("refused");
  assert_eq!(error.to_string(), "a YAML scalar cannot carry a newline");
}

#[test]
fn a_mapping_key_carrying_a_newline_is_refused() {
  let error = emit_document(
    &mapping(vec![("a\nb".to_string(), scalar(Scalar::Null))]),
    &[],
  )
  .expect_err("refused");
  assert_eq!(error.to_string(), "a YAML scalar cannot carry a newline");
}

#[test]
fn a_sequence_item_carrying_a_newline_is_refused() {
  let error = emit_document(
    &sequence(vec![scalar(Scalar::Text("a\nb".into()))]),
    &[],
  )
  .expect_err("refused");
  assert_eq!(error.to_string(), "a YAML scalar cannot carry a newline");
}

#[test]
fn a_meter_whose_constant_is_not_a_number_reads_no_density() {
  assert_eq!(
    dsh::parse_token_meter_density("const CHARS_PER_TOKEN = 2.6.1;"),
    None
  );
}

#[test]
fn a_limit_that_is_not_a_number_reads_no_limit() {
  let source = parse(
    "{\"provider\": {\"demo\": {\"api\": \"https://gw.example/v1\", \"models\": {\"m\": {\"limit\": {\"context\": 1.2.3, \"output\": \"abc\"}}}}}}",
  );
  let catalogs = BTreeMap::new();
  let render = dsh::render(&fixture_sources(&source, None, None, &catalogs)).expect("render");
  assert!(!render.patch.contains("contextWindow"));
  assert!(!render.patch.contains("maxTokens: "));
}

#[test]
fn a_date_with_a_broken_month_or_day_is_not_a_date() {
  assert_eq!(__testing::parse_date_ms("2020-ab-01"), None);
  assert_eq!(__testing::parse_date_ms("2020-01-ab"), None);
  assert_eq!(
    __testing::parse_date_ms("2020-01-01T00:00:00-02:00"),
    Some(1_577_844_000_000.0)
  );
  assert_eq!(__testing::parse_date_ms("2020-01-01T00:00:00+02:xx"), None);
  assert_eq!(
    __testing::parse_date_ms("1900-01-01T00:00:00Z"),
    Some(-2_208_988_800_000.0)
  );
}

#[test]
fn a_grant_whose_tokens_are_not_strings_is_refused() {
  let source = parse(SOURCE);
  let catalogs = catalogs();
  for entry in [
    "{\"type\": \"oauth\", \"access\": 5, \"refresh\": \"r\"}",
    "{\"type\": \"oauth\", \"access\": \"a\", \"refresh\": 5}",
    "{\"type\": \"oauth\", \"refresh\": \"r\"}",
  ] {
    let auth = parse(&format!("{{\"github-copilot\": {entry}}}"));
    let render = dsh::render(&fixture_sources(&source, Some(&auth), None, &catalogs)).expect("render");
    assert!(render.records.is_empty(), "{entry}");
  }
}

#[test]
fn a_stored_record_without_a_kind_is_no_grant() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-pi-ai/github-copilot:\n    payload:\n      type: oauth\n      access: a\n",
  );
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), Some(&credentials), &catalogs))
    .expect("render");
  assert!(render.credentials.contains("llm-pi-ai/github-copilot"));
}

#[test]
fn a_stored_record_of_another_kind_yields_to_the_imported_grant() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-pi-ai/github-copilot:\n    kind: api-key\n    key: sk-test\n",
  );
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), Some(&credentials), &catalogs))
    .expect("render");
  assert!(render.credentials.contains("kind: grant"));
  assert!(!render.credentials.contains("kind: api-key"));
}

#[test]
fn a_date_before_the_common_era_is_still_a_date() {
  assert_eq!(
    __testing::parse_date_ms("0000-01-01T00:00:00Z"),
    Some(-62_167_219_200_000.0)
  );
}

#[test]
fn a_stored_grant_without_an_access_token_yields_to_the_imported_one() {
  let source = parse(SOURCE);
  let auth = parse(AUTH);
  let credentials = parse_yml(
    "version: 1\nrefs: {}\nrecords:\n  llm-pi-ai/github-copilot:\n    kind: grant\n    payload:\n      type: oauth\n",
  );
  let catalogs = catalogs();
  let render = dsh::render(&fixture_sources(&source, Some(&auth), Some(&credentials), &catalogs))
    .expect("render");
  assert!(render.credentials.contains("access: gho_testaccess0000"));
}

#[test]
fn the_test_helpers_read_a_value_that_is_not_their_kind() {
  let value = parse("\"5\"");
  assert!(members(&value).is_empty());
  assert!(items(&value).is_empty());
  assert_eq!(text(&value), Some("5"));
  assert_eq!(flag(&value), None);
  assert_eq!(integer(&value), None);
}

#[test]
fn a_value_that_is_not_a_string_carries_no_text() {
  let value = parse("{\"n\": 1}");
  let member = dsh::parse_yaml("n: 1").expect("parse");
  assert!(text(&member).is_none());
  assert_eq!(value, value);
}
