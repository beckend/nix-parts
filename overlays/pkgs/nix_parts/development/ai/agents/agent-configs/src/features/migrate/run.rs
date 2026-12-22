//! The migration runs: rebuild a consumer's configuration from opencode's
//! source of truth, through the crate's filesystem port.
//!
//! Both runs follow the same shape the deno tools had: read the source,
//! harvest the API keys that are already in place (the live credential
//! store wins over the harvested ones), back the destination up, write the
//! new document, and report what changed.

use crate::errors::AppError;
use crate::features::configs::ConfigFs;
use crate::features::formats::{json, toml};
use crate::features::migrate::jsonutil::dict_entries;
use crate::features::migrate::maki;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What one maki migration run did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MakiOutcome {
  /// The provider slugs the document carries.
  pub providers: Vec<String>,
  /// How many API keys the document carries.
  pub key_count: usize,
  /// The destination backup, when the destination existed.
  pub backup: Option<PathBuf>,
  /// The OAuth credential files: the path and whether it changed.
  pub credentials: Vec<(PathBuf, bool)>,
}

/// Parse a JSON document, keeping its source order, and annotate the error
/// with its path.
fn parse_ordered_json(
  text: &str,
  path: &Path,
) -> Result<crate::features::formats::json::Ordered, AppError> {
  json::parse_ordered(text).map_err(|message| AppError::Parse {
    path: path.display().to_string(),
    message,
  })
}

/// The backup path a migration writes next to its destination.
#[must_use]
pub fn backup_path(destination: &Path, stamp: &str) -> PathBuf {
  let mut name = destination
    .file_name()
    .map(|n| n.to_string_lossy().to_string())
    .unwrap_or_default();
  name.push_str(".bak-");
  name.push_str(stamp);
  destination.with_file_name(name)
}

/// What one dsh migration run did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DshOutcome {
  /// The provider slugs the patch layer routes.
  pub providers: Vec<String>,
  /// The credential keys written.
  pub keys: Vec<String>,
  /// The OAuth grant record keys written.
  pub records: Vec<String>,
  /// The report lines of the run (skipped, adjusted, notes).
  pub report: Vec<String>,
  /// The patch layer's backup, when it existed.
  pub backup: Option<PathBuf>,
  /// The credentials document's backup, when it existed.
  pub credentials_backup: Option<PathBuf>,
}

/// The directory holding pi-ai's provider catalogs inside an install tree.
#[must_use]
pub fn catalog_dir(install_dir: &Path) -> PathBuf {
  install_dir.join("node_modules/@earendil-works/pi-ai/dist/providers/data")
}

/// The token meter's source files inside an install tree, in the order the
/// deno tool read them (the subpath copy first).
#[must_use]
pub fn token_meter_files(install_dir: &Path) -> Vec<PathBuf> {
  let package = install_dir.join("node_modules/@deepseek-ai/dsh-token-meter");
  vec![
    package.join("lib/types/estimate.js"),
    package.join("lib/index.js"),
  ]
}

/// The credentials document and its snapshots, newest snapshot first.
fn credential_candidates(fs: &dyn ConfigFs, credentials_path: &Path) -> Vec<PathBuf> {
  let mut candidates = vec![credentials_path.to_path_buf()];
  let Some(dir) = credentials_path.parent() else {
    return candidates;
  };
  let Ok(names) = fs.read_dir_file_names(dir) else {
    return candidates;
  };
  let prefix = format!(
    "{}.bak-",
    credentials_path
      .file_name()
      .map(|n| n.to_string_lossy().to_string())
      .unwrap_or_default()
  );
  let mut backups: Vec<String> = names
    .into_iter()
    .filter(|name| name.starts_with(&prefix))
    .collect();
  backups.sort();
  backups.reverse();
  candidates.extend(backups.into_iter().map(|name| dir.join(name)));
  candidates
}

/// Rebuild dsh's provider layer and credentials document from opencode's
/// source of truth.
///
/// # Errors
/// Propagates I/O and parse errors.
pub fn dsh(
  fs: &dyn ConfigFs,
  source: &Path,
  destination: &Path,
  credentials_path: &Path,
  auth_source: Option<&Path>,
  install_dir: &Path,
  stamp: &str,
  // the generated document lands in its canonical sorted form
  sort: bool,
) -> Result<DshOutcome, AppError> {
  let source_text = fs.read_to_string(source)?;
  let source_value = parse_ordered_json(&source_text, source)?;

  let auth_value = match auth_source {
    | Some(path) if fs.exists(path) => {
      let text = fs.read_to_string(path)?;
      let ordered = parse_ordered_json(&text, path)?;
      Some(ordered)
    }
    | _ => None,
  };
  let auth_path = auth_source.map(|p| p.display().to_string());

  // The credentials document and its snapshots, in the deno tool's order.
  // The two harvests differ on purpose: the REFERENCES come from the first
  // candidate that holds one (a document that holds none is a user who
  // signed out), the RECORDS from the first candidate that parses at all
  // (a document that parses but holds no records is the same user signed
  // out — falling back would resurrect what they removed).
  let mut parsed_credentials: Vec<crate::features::formats::json::Ordered> = Vec::new();
  for candidate in credential_candidates(fs, credentials_path) {
    let Ok(text) = fs.read_to_string(&candidate) else {
      continue;
    };
    let Ok(parsed) = crate::features::migrate::dsh::parse_yaml(&text) else {
      continue;
    };
    parsed_credentials.push(parsed);
  }
  let records_source = parsed_credentials.first();
  let refs_source = parsed_credentials
    .iter()
    .find(|document| crate::features::migrate::dsh::has_refs(document))
    .or(records_source);

  // pi-ai's catalogs: one JSON file per provider, all read so the plan can
  // look up whichever route needs one.
  let mut catalogs = BTreeMap::new();
  let catalog_dir = catalog_dir(install_dir);
  if let Ok(names) = fs.read_dir_file_names(&catalog_dir) {
    for name in names.iter().filter(|name| name.ends_with(".json")) {
      let path = catalog_dir.join(name);
      let Ok(text) = fs.read_to_string(&path) else {
        continue;
      };
      let provider = name.trim_end_matches(".json");
      if let Some(catalog) = crate::features::migrate::dsh::parse_catalog(provider, &text) {
        catalogs.insert(provider.to_string(), catalog);
      }
    }
  }

  // the token meter's density decides how much of a model's window dsh may
  // be told it has
  let mut density = None;
  for file in token_meter_files(install_dir) {
    if let Ok(text) = fs.read_to_string(&file)
      && let Some(value) = crate::features::migrate::dsh::parse_token_meter_density(&text)
    {
      density = Some(value);
      break;
    }
  }

  let source_path = source.display().to_string();
  let sources = crate::features::migrate::dsh::DshSources {
    source: &source_value,
    auth: auth_value.as_ref(),
    auth_path: auth_path.as_deref(),
    credentials: records_source,
    credential_refs: refs_source,
    catalogs: &catalogs,
    density,
    source_path: &source_path,
  };
  let rendered = crate::features::migrate::dsh::render(&sources).map_err(|message| {
    AppError::Parse {
      path: destination.display().to_string(),
      message,
    }
  })?;
  // the generated patch lands in its canonical sorted form
  let patch = rendered.patch;
  let patch = if sort {
    crate::features::configs::sort_text(
      crate::features::configs::Format::Yaml,
      &destination.display().to_string(),
      &patch,
    )?.text
  } else {
    patch
  };

  let backup = if fs.exists(destination) {
    let path = backup_path(destination, stamp);
    fs.copy(destination, &path)?;
    Some(path)
  } else {
    None
  };
  let credentials_backup = if fs.exists(credentials_path) {
    let path = backup_path(credentials_path, stamp);
    fs.copy(credentials_path, &path)?;
    Some(path)
  } else {
    None
  };
  if let Some(parent) = destination.parent()
    && !parent.as_os_str().is_empty()
  {
    fs.create_dir_all(parent)?;
  }
  fs.write_atomic(destination, &patch)?;
  if let Some(parent) = credentials_path.parent()
    && !parent.as_os_str().is_empty()
  {
    fs.create_dir_all(parent)?;
  }
  fs.write_secret(credentials_path, &rendered.credentials)?;

  Ok(DshOutcome {
    providers: rendered.providers,
    keys: rendered.keys,
    records: rendered.records,
    report: rendered.report,
    backup,
    credentials_backup,
  })
}
/// The API keys already in place: the destination's own keys, or the ones
/// rescued from the newest backup when the destination no longer parses.
fn harvest_existing_keys(fs: &dyn ConfigFs, destination: &Path) -> BTreeMap<String, String> {
  let mut candidates = vec![destination.to_path_buf()];
  if let Some(dir) = destination.parent() {
    if let Ok(names) = fs.read_dir_file_names(dir) {
      let prefix = format!(
        "{}.bak-",
        destination
          .file_name()
          .map(|n| n.to_string_lossy().to_string())
          .unwrap_or_default()
      );
      let mut backups: Vec<String> = names
        .into_iter()
        .filter(|name| name.starts_with(&prefix))
        .collect();
      backups.sort();
      backups.reverse();
      candidates.extend(backups.into_iter().map(|name| dir.join(name)));
    }
  }
  for candidate in candidates {
    let Ok(text) = fs.read_to_string(&candidate) else {
      continue;
    };
    let Ok((parsed, _)) = toml::parse(&text) else {
      continue;
    };
    let keys = maki::harvest_keys(&parsed);
    if !keys.is_empty() {
      return keys;
    }
  }
  BTreeMap::new()
}

/// Rebuild maki's `providers.toml` from opencode's source of truth and
/// migrate the OAuth credentials into maki's auth store.
///
/// # Errors
/// Propagates I/O and parse errors.
pub fn maki(
  fs: &dyn ConfigFs,
  source: &Path,
  destination: &Path,
  auth_source: Option<&Path>,
  auth_dir: &Path,
  stamp: &str,
  // the generated document lands in its canonical sorted form
  sort: bool,
) -> Result<MakiOutcome, AppError> {
  let source_text = fs.read_to_string(source)?;
  let source_ordered = parse_ordered_json(&source_text, source)?;
  let source_value = json::to_val(&source_ordered);
  let order = crate::features::migrate::ordered::source_order(&source_ordered);

  let mut keys = harvest_existing_keys(fs, destination);

  let auth_value = match auth_source {
    | Some(path) if fs.exists(path) => {
      let text = fs.read_to_string(path)?;
      let ordered = parse_ordered_json(&text, path)?;
      Some(json::to_val(&ordered))
    }
    | _ => None,
  };
  if let Some(auth) = &auth_value {
    for (slug, key) in maki::load_auth_keys(auth) {
      keys.insert(slug, key);
    }
  }

  let rendered = maki::render(&source_value, &keys, &order);
  // the generated document lands in its canonical sorted form
  let text = if sort {
    crate::features::configs::sort_text(
      crate::features::configs::Format::Toml,
      &destination.display().to_string(),
      &rendered,
    )?.text
  } else {
    rendered
  };
  let providers = crate::features::migrate::jsonutil::get(&source_value, "provider")
    .and_then(crate::features::formats::Val::as_table)
    .map(|t| t.keys().cloned().collect())
    .unwrap_or_default();

  if let Some(parent) = destination.parent()
    && !parent.as_os_str().is_empty()
  {
    fs.create_dir_all(parent)?;
  }

  let backup = if fs.exists(destination) {
    let path = backup_path(destination, stamp);
    fs.copy(destination, &path)?;
    Some(path)
  } else {
    None
  };
  fs.write_atomic(destination, &text)?;

  let mut credentials = Vec::new();
  if let Some(auth) = &auth_value {
    for (slug, entry) in dict_entries(auth) {
      let Some(creds) = maki::map_oauth_entry(entry) else {
        continue;
      };
      let slug = maki::maki_slug(slug);
      let path = auth_dir.join(format!("{slug}.json"));
      fs.create_dir_all(auth_dir)?;
      let text = maki::render_maki_credentials(&creds);
      // a file that is not there yet is written, not left alone
      let changed = match fs.read_to_string(&path) {
        | Ok(existing) => existing != text,
        | Err(_) => true,
      };
      if changed {
        if fs.exists(&path) {
          fs.copy(&path, &backup_path(&path, stamp))?;
        }
        fs.write_secret(&path, &text)?;
      }
      credentials.push((path, changed));
    }
  }

  Ok(MakiOutcome {
    providers,
    key_count: keys.len(),
    backup,
    credentials,
  })
}
