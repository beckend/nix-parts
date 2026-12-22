//! The maki migration: opencode's provider JSON → maki's `providers.toml`,
//! plus the OAuth credentials that live in maki's own auth store.
//!
//! A port of the deno `migrate-opencode-to-maki` tool (itself a port of the
//! superseded Python script): protocol inference, base-url normalization,
//! tier selection, thinking-field fragments, model emission order and
//! pricing formatting all mirror it, and the generated document is
//! byte-compatible with what it wrote.

use crate::features::formats::Val;
use crate::features::migrate::jsonutil::{
  as_bool, as_int, as_number, as_str, coerce_json, dict_entries, get, is_truthy, plain_dict,
  rename_camel,
};
use crate::features::migrate::ordered::SourceOrder;
use crate::features::migrate::toml_inline::{emit_toml_inline, quote_toml, repr_float};
use std::collections::BTreeMap;

/// The openai-compatible npm packages and the protocol they speak.
const NPM_TO_PROTOCOL: &[(&str, &str)] = &[
  ("@ai-sdk/anthropic", "anthropic"),
  ("@ai-sdk/openai-compatible", "openai"),
];

/// Local quantized providers default to tier `weak` instead of `medium`.
const LOCAL_SLUGS: &[&str] = &["linken", "linken-strix-halo-1", "linken-pipeline"];

/// The thinking levels maki's openai path understands.
const SUPPORTED_THINKING_LEVELS: &[&str] = &[
  "off", "adaptive", "minimal", "low", "medium", "high", "xhigh", "max",
];

/// The modality probes that mark a model as vision-capable.
const VISION_PROBES: &[&str] = &["image", "video", "pdf"];

/// The keys opencode uses to carry a variant's effort.
const EFFORT_KEYS: &[&str] = &["reasoningEffort", "effort"];

/// opencode provider key → maki provider slug. Unknown slugs pass through.
const OPCODE_TO_MAKI_SLUGS: &[(&str, &str)] = &[("github-copilot", "copilot")];

/// maki provider slugs it compiles in itself, so `providers.toml` needs no
/// entry for them.
const MAKI_BUILTIN_SLUGS: &[&str] = &["copilot"];

/// The public GitHub host, which maki treats as its default.
const DEFAULT_GITHUB_HOST: &str = "github.com";

/// The protocol a provider speaks, inferred from its npm package.
#[must_use]
pub fn infer_protocol(provider: &Val) -> &'static str {
  let npm = get(provider, "npm").and_then(as_str).unwrap_or("");
  NPM_TO_PROTOCOL
    .iter()
    .find(|(name, _)| *name == npm)
    .map_or("openai", |(_, protocol)| *protocol)
}

/// The base URL a provider is reached at, normalized for its protocol.
#[must_use]
pub fn normalize_base_url(provider: &Val, protocol: &str) -> Option<String> {
  let api = get(provider, "api").and_then(as_str).unwrap_or("");
  let options = get(provider, "options");
  let base_url = options
    .and_then(|o| get(o, "baseURL"))
    .and_then(as_str)
    .unwrap_or("");
  let raw = if api.is_empty() { base_url } else { api };
  if raw.is_empty() {
    return None;
  }
  let stripped = raw.trim_end_matches('/');
  if protocol == "anthropic" && stripped.ends_with("/v1") {
    return Some(stripped[..stripped.len() - 3].trim_end_matches('/').to_string());
  }
  Some(stripped.to_string())
}

/// The effort a variant payload states, under whichever spelling it uses.
#[must_use]
pub fn variant_effort(payload: &Val) -> Option<&Val> {
  for key in EFFORT_KEYS {
    if let Some(value) = get(payload, key)
      && !matches!(value, Val::Raw(r) if r == "null")
    {
      return Some(value);
    }
  }
  None
}

/// Convert a variant payload's effort into a fragment maki's openai path
/// merges into the request body.
#[must_use]
pub fn parse_variant_fragment(value: &Val) -> BTreeMap<String, Val> {
  if let Some(table) = plain_dict(value) {
    return renamed_table(table);
  }
  if let Some(text) = as_str(value) {
    // Could be a JSON-encoded fragment ("{\"x\": 1}") or a bare effort word.
    let parsed = match crate::features::formats::json::parse(text) {
      | Ok(parsed) => parsed,
      | Err(_) => {
        if matches!(text, "NaN" | "Infinity" | "-Infinity") {
          return BTreeMap::new();
        }
        Val::Str(text.to_string())
      }
    };
    if let Some(table) = plain_dict(&parsed) {
      return renamed_table(table);
    }
    if let Some(word) = as_str(&parsed) {
      let mut out = BTreeMap::new();
      out.insert("reasoning_effort".to_string(), Val::Str(word.to_string()));
      return out;
    }
    return BTreeMap::new();
  }
  BTreeMap::new()
}

/// A table whose keys go through the camelCase renaming.
fn renamed_table(table: &BTreeMap<String, Val>) -> BTreeMap<String, Val> {
  table
    .iter()
    .map(|(key, value)| (rename_camel(key).to_string(), coerce_json(value)))
    .collect()
}

/// The openai wire fragment for a variant payload's effort: the field is
/// `reasoning_effort` whichever spelling opencode used to state it.
#[must_use]
pub fn effort_fragment(payload: &Val) -> BTreeMap<String, Val> {
  let mut table = parse_variant_fragment(variant_effort(payload).unwrap_or(&Val::Raw(
    "null".into(),
  )));
  if table.contains_key("effort") && !table.contains_key("reasoning_effort")
    && let Some(effort) = table.remove("effort")
  {
    table.insert("reasoning_effort".to_string(), effort);
  }
  table
}

/// The thinking-mode fragments of one model, or none when the model states
/// none. `variant_order` names the modes in the order the source states
/// them.
#[must_use]
pub fn thinking_fields(
  model: &Val,
  protocol: &str,
  variant_order: &[String],
) -> Option<Vec<(String, Val)>> {
  if protocol != "openai" {
    return None;
  }
  let mut fragments: Vec<(String, Val)> = Vec::new();
  if let Some(variants) = get(model, "variants")
    && let Some(variants) = plain_dict(variants)
  {
    let entries: Vec<(&String, &Val)> = if variant_order.is_empty() {
      variants.iter().collect()
    } else {
      variant_order
        .iter()
        .filter_map(|mode| variants.get_key_value(mode))
        .collect()
    };
    for (mode, payload) in entries {
      if !SUPPORTED_THINKING_LEVELS.contains(&mode.as_str()) {
        continue;
      }
      if plain_dict(payload).is_none() {
        continue;
      }
      let fields = effort_fragment(payload);
      if !fields.is_empty() {
        fragments.push((mode.clone(), Val::Table(fields)));
      }
    }
  }

  let interleaved = get(model, "interleaved").and_then(plain_dict);
  let field_name = interleaved.and_then(|i| i.get("field"));
  if let Some(field_name) = field_name
    && is_truthy(field_name)
    && get(model, "reasoning").and_then(as_bool) == Some(true)
  {
    let key = as_str(field_name).map_or_else(|| format!("{field_name:?}"), str::to_string);
    let mut adaptive = BTreeMap::new();
    adaptive.insert(key.clone(), Val::Str(String::new()));
    if !fragments.iter().any(|(name, _)| name == "adaptive") {
      fragments.push(("adaptive".to_string(), Val::Table(adaptive)));
    }
    let mut off = BTreeMap::new();
    off.insert(key, Val::Raw("null".into()));
    if !fragments.iter().any(|(name, _)| name == "off") {
      fragments.push(("off".to_string(), Val::Table(off)));
    }
  }

  if fragments.is_empty() { None } else { Some(fragments) }
}

/// The TOML lines that carry the thinking fragments of one provider.
#[must_use]
pub fn emit_thinking_fields(fragments: &[(String, Val)], slug: &str) -> Vec<String> {
  let mut lines = vec![String::new(), format!("[{slug}.models.thinking_fields]")];
  for (mode, fields) in fragments {
    let Some(fields) = plain_dict(fields) else {
      continue;
    };
    let present: BTreeMap<&String, &Val> = fields
      .iter()
      .filter(|(_, v)| !matches!(v, Val::Raw(r) if r == "null"))
      .collect();
    if present.is_empty() {
      continue;
    }
    let owned: BTreeMap<String, Val> = present
      .into_iter()
      .map(|(k, v)| (k.clone(), v.clone()))
      .collect();
    match emit_toml_inline(&Val::Table(owned)) {
      | Ok(value) => lines.push(format!("{mode} = {value}")),
      | Err(_) => continue,
    }
  }
  lines
}

/// Whether a model's input modalities include a vision probe.
#[must_use]
pub fn vision_input(input: Option<&Val>) -> bool {
  match input {
    | Some(Val::Array(items)) => items.iter().any(|item| {
      as_str(item).is_some_and(|s| VISION_PROBES.iter().any(|probe| s.contains(probe)))
    }),
    | Some(Val::Str(s)) => VISION_PROBES.iter().any(|probe| s.contains(probe)),
    | Some(Val::Table(t)) => VISION_PROBES.iter().any(|probe| t.contains_key(*probe)),
    | _ => false,
  }
}

/// The TOML lines of one model entry.
#[must_use]
pub fn emit_model(
  model_id: &str,
  model: &Val,
  default_tier: &str,
  protocol: &str,
  slug: &str,
  variant_order: &[String],
) -> Vec<String> {
  let id = get(model, "id").and_then(as_str).unwrap_or(model_id);
  let mut lines = vec![String::new(), format!("[[{slug}.models]]")];
  lines.push(format!("id = {}", quote_toml(id)));
  lines.push(format!("tier = {}", quote_toml(default_tier)));

  let limits = get(model, "limit").and_then(plain_dict);
  if let Some(context) = limits.and_then(|l| l.get("context")).and_then(as_int) {
    lines.push(format!("context_window = {context}"));
  }
  if let Some(output) = limits.and_then(|l| l.get("output")).and_then(as_int) {
    lines.push(format!("max_output_tokens = {output}"));
  }

  if let Some(tool_call) = get(model, "tool_call").and_then(as_bool) {
    lines.push(format!("supports_tool_examples = {tool_call}"));
  }

  match get(model, "reasoning").and_then(as_bool) {
    | Some(true) => {
      lines.push("supports_thinking = true".to_string());
      lines.push("requires_thinking = false".to_string());
    }
    | Some(false) => lines.push("supports_thinking = false".to_string()),
    | None => {}
  }

  let modalities = get(model, "modalities").and_then(plain_dict);
  if modalities
    .and_then(|m| m.get("input"))
    .is_some_and(|input| vision_input(Some(input)))
  {
    lines.push("supports_vision = true".to_string());
  }

  let cost = get(model, "cost").and_then(plain_dict);
  let pricing = [
    ("pricing_input", cost.and_then(|c| c.get("input"))),
    ("pricing_output", cost.and_then(|c| c.get("output"))),
    ("pricing_cache_write", cost.and_then(|c| c.get("cache_write"))),
    ("pricing_cache_read", cost.and_then(|c| c.get("cache_read"))),
  ];
  if pricing
    .iter()
    .any(|(_, value)| value.is_some_and(|v| as_number(v).is_some()))
  {
    lines.push(String::new());
    for (name, value) in pricing {
      if let Some(value) = value
        && let Some(number) = as_number(value)
      {
        lines.push(format!("{name} = {}", repr_float(number)));
      }
    }
  }

  if let Some(fragments) = thinking_fields(model, protocol, variant_order) {
    lines.extend(emit_thinking_fields(&fragments, slug));
  }

  lines
}

/// The TOML lines of one provider.
#[must_use]
pub fn render_provider(
  slug: &str,
  provider: &Val,
  api_key: &str,
  order: &SourceOrder,
) -> Vec<String> {
  let protocol = infer_protocol(provider);
  let models = get(provider, "models").and_then(plain_dict);
  let default_tier = if LOCAL_SLUGS.contains(&slug) { "weak" } else { "medium" };
  let mut lines = vec![String::new(), format!("[{slug}]")];
  let name = get(provider, "name").and_then(as_str).unwrap_or(slug);
  lines.push(format!("display_name = {}", quote_toml(name)));
  lines.push(format!("protocol = {}", quote_toml(protocol)));
  if let Some(base_url) = normalize_base_url(provider, protocol) {
    lines.push(format!("base_url = {}", quote_toml(&base_url)));
  }
  let model_ids: Vec<String> = match order.models.get(slug) {
    | Some(ids) => ids.clone(),
    | None => models
      .map(|t| t.keys().cloned().collect())
      .unwrap_or_default(),
  };
  if let Some(first) = model_ids.first() {
    lines.push(format!("default_model = {}", quote_toml(first)));
  }
  lines.push("discover_models = false".to_string());
  lines.push(format!("api_key = {}", quote_toml(api_key)));

  if let Some(models) = models {
    for model_id in &model_ids {
      let Some(model) = models.get(model_id) else {
        continue;
      };
      let variants = order
        .variants
        .get(&format!("{slug}/{model_id}"))
        .cloned()
        .unwrap_or_default();
      lines.extend(emit_model(
        model_id,
        model,
        default_tier,
        protocol,
        slug,
        &variants,
      ));
    }
  }
  lines
}

/// Render the whole `providers.toml` document.
#[must_use]
pub fn render(
  source: &Val,
  existing_keys: &BTreeMap<String, String>,
  order: &SourceOrder,
) -> String {
  let providers = get(source, "provider").and_then(plain_dict);
  let mut lines = vec![
    "# Generated from ~/.config/opencode/opencode.json by migrate-opencode-to-maki (agent-configs).".to_string(),
    "# Schema: maki-config/src/providers.rs (ProviderDef / ModelDef).".to_string(),
    "# Top-level tables are provider slugs, model tables are [[<slug>.models]],".to_string(),
    "# and per-model thinking modes live under [[<slug>.models.thinking_fields]].".to_string(),
    "# API keys come from opencode auth.json (type \"api\"), falling back to the prior providers.toml.".to_string(),
    "# Per-model tier defaults to medium, except local quantized providers which use weak.".to_string(),
    String::new(),
  ];
  let slugs: Vec<String> = if order.providers.is_empty() {
    providers
      .map(|t| t.keys().cloned().collect())
      .unwrap_or_default()
  } else {
    order.providers.clone()
  };
  if let Some(providers) = providers {
    for slug in slugs {
      let Some(provider) = providers.get(&slug) else {
        continue;
      };
      let api_key = existing_keys.get(&slug).map_or("", String::as_str);
      lines.extend(render_provider(&slug, provider, api_key, order));
    }
  }
  let text = lines.join("\n");
  format!("{}\n", text.trim_end())
}

/// Harvest `{slug: api_key}` from a parsed `providers.toml` document.
#[must_use]
pub fn harvest_keys(config: &Val) -> BTreeMap<String, String> {
  let mut keys = BTreeMap::new();
  for (slug, provider) in dict_entries(config) {
    let Some(provider) = plain_dict(provider) else {
      continue;
    };
    let Some(api_key) = provider.get("api_key") else {
      continue;
    };
    if !is_truthy(api_key) {
      continue;
    }
    let value = match api_key {
      | Val::Str(s) => s.clone(),
      | Val::Int(i) => i.to_string(),
      | Val::Float(f) => f.to_string(),
      | Val::Bool(b) => b.to_string(),
      | Val::Raw(r) => r.clone(),
      | other => format!("{other:?}"),
    };
    keys.insert(slug.clone(), value);
  }
  keys
}

/// Harvest `{slug: api_key}` from an opencode `auth.json`: every
/// `type: "api"` entry's `key`.
#[must_use]
pub fn load_auth_keys(auth: &Val) -> BTreeMap<String, String> {
  let mut keys = BTreeMap::new();
  for (slug, entry) in dict_entries(auth) {
    let Some(entry) = plain_dict(entry) else {
      continue;
    };
    if entry.get("type").and_then(as_str) != Some("api") {
      continue;
    }
    let Some(key) = entry.get("key").and_then(as_str) else {
      continue;
    };
    if !key.is_empty() {
      keys.insert(slug.clone(), key.to_string());
    }
  }
  keys
}

/// The maki slug an opencode auth entry maps to.
#[must_use]
pub fn maki_slug(opencode_slug: &str) -> String {
  OPCODE_TO_MAKI_SLUGS
    .iter()
    .find(|(from, _)| *from == opencode_slug)
    .map_or_else(|| opencode_slug.to_string(), |(_, to)| (*to).to_string())
}

/// The bearer token to migrate, or none when the entry carries none.
///
/// `refresh` first: opencode's Copilot plugin sends `auth.refresh` as the
/// bearer for model discovery and every request, so it is the token the
/// credential is actually proven to work with.
#[must_use]
pub fn pick_bearer_token(entry: &Val) -> Option<String> {
  for field in ["refresh", "access"] {
    if let Some(value) = get(entry, field).and_then(as_str)
      && is_truthy(&Val::Str(value.to_string()))
    {
      return Some(value.to_string());
    }
  }
  None
}

/// Whether an auth entry is an opencode OAuth credential.
#[must_use]
pub fn is_oauth_entry(entry: Option<&Val>) -> bool {
  let Some(entry) = entry else {
    return false;
  };
  get(entry, "type").and_then(as_str) == Some("oauth") && pick_bearer_token(entry).is_some()
}

/// The host maki should talk GraphQL to, or none for the public github.com.
#[must_use]
pub fn normalize_host(entry: &Val) -> Option<String> {
  let raw = get(entry, "enterpriseUrl").and_then(as_str).unwrap_or("").trim();
  let host = raw
    .to_ascii_lowercase()
    .trim_start_matches("https://")
    .trim_start_matches("http://")
    .trim_end_matches('/')
    .to_string();
  if host.is_empty() || host == DEFAULT_GITHUB_HOST {
    None
  } else {
    Some(host)
  }
}

/// A maki credentials file, mirroring `ProviderCredentials` field order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MakiCredentials {
  /// The bearer token.
  pub api_key: String,
  /// The GraphQL host, for GitHub Enterprise.
  pub host: Option<String>,
}

/// Map one opencode OAuth entry to maki credentials.
#[must_use]
pub fn map_oauth_entry(entry: &Val) -> Option<MakiCredentials> {
  if !is_oauth_entry(Some(entry)) {
    return None;
  }
  let token = pick_bearer_token(entry)?;
  let host = normalize_host(entry);
  Some(MakiCredentials { api_key: token, host })
}

/// JSON-quote a string the way `JSON.stringify` does: only `"`, `\` and
/// control characters are escaped; every other code point stays literal.
#[must_use]
fn json_quote(value: &str) -> String {
  let mut out = String::with_capacity(value.len() + 2);
  out.push('"');
  for ch in value.chars() {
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
  out
}

/// Serialize maki credentials to the exact text maki's loader expects.
#[must_use]
pub fn render_maki_credentials(creds: &MakiCredentials) -> String {
  let mut entries = vec![format!("  \"api_key\": {}", json_quote(&creds.api_key))];
  if let Some(host) = &creds.host {
    entries.push(format!("  \"host\": {}", json_quote(host)));
  }
  format!("{{\n{}\n}}\n", entries.join(",\n"))
}

/// Whether a maki slug is compiled into maki itself, so `providers.toml`
/// needs no entry for it.
#[must_use]
pub fn is_builtin_slug(slug: &str) -> bool {
  MAKI_BUILTIN_SLUGS.contains(&slug)
}
