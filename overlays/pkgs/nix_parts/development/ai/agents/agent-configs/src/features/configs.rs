//! The three known AI agent config files and the operations over them.
//!
//! SANS-IO SPLIT: every function here either works on TEXT (the pure core:
//! parsing, sorting, comparing — no filesystem, no clock) or takes a
//! [`ConfigFs`] port (the only I/O surface). The binary wires [`RealFs`];
//! tests wire `MockConfigFs` (mockall) and drive the logic without touching
//! a real filesystem — the sans-io crate's pattern, applied to file
//! operations.

use crate::errors::AppError;
use crate::features::formats::{self, Val};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Serializes tests that mutate the `AGENT_CONFIGS_*` env overrides: the
/// overrides are process-global and every `resolve()` reads them, so two
/// parallel tests would otherwise see each other's paths.
static ENV_LOCK: Mutex<()> = Mutex::new(());

/// Hold this while a test sets/clears `AGENT_CONFIGS_*` env vars.
#[must_use]
pub fn env_lock() -> MutexGuard<'static, ()> {
  // a test that panicked while holding the lock poisons it; the next
  // holder gets the lock anyway — the env vars are cleaned up before the
  // assertions, so the lock's state is never what the test is about
  ENV_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The filesystem port for the config operations.
#[cfg_attr(test, mockall::automock)]
pub trait ConfigFs: Send + Sync {
  /// Read a file's full text.
  ///
  /// # Errors
  /// Propagates the I/O error.
  fn read_to_string(&self, path: &Path) -> Result<String, AppError>;

  /// Write a file atomically (temp sibling + rename).
  ///
  /// # Errors
  /// Propagates the I/O error.
  fn write_atomic(&self, path: &Path, content: &str) -> Result<(), AppError>;

  /// Write a secret file atomically with mode 0600 (the credential
  /// documents the migrations generate).
  ///
  /// # Errors
  /// Propagates the I/O error.
  fn write_secret(&self, path: &Path, content: &str) -> Result<(), AppError>;

  /// Copy a file to a new path.
  ///
  /// # Errors
  /// Propagates the I/O error.
  fn copy(&self, from: &Path, to: &Path) -> Result<(), AppError>;

  /// Whether a path exists.
  fn exists(&self, path: &Path) -> bool;

  /// Create a directory and its parents.
  ///
  /// # Errors
  /// Propagates the I/O error.
  fn create_dir_all(&self, path: &Path) -> Result<(), AppError>;

  /// The file names directly inside a directory.
  ///
  /// # Errors
  /// Propagates the I/O error.
  fn read_dir_file_names(&self, dir: &Path) -> Result<Vec<String>, AppError>;
}

/// Write a file with a unix mode, set at creation (so the secret is never
/// readable by anyone else, not even for the moment between the write and
/// a later chmod).
fn write_with_mode(path: &Path, content: &str, mode: u32) -> std::io::Result<()> {
  #[cfg(unix)]
  {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
      .write(true)
      .create(true)
      .truncate(true)
      .mode(mode)
      .open(path)?;
    file.write_all(content.as_bytes())?;
    Ok(())
  }
  #[cfg(not(unix))]
  {
    let _ = mode;
    fs_err::write(path, content)
  }
}

/// The real filesystem port (fs_err-backed), wired by the binary.
#[derive(Debug)]
pub struct RealFs;

impl ConfigFs for RealFs {
  fn read_to_string(&self, path: &Path) -> Result<String, AppError> {
    fs_err::read_to_string(path).map_err(|e| AppError::Path {
      path: path.display().to_string(),
      source: e,
    })
  }

  fn write_atomic(&self, path: &Path, content: &str) -> Result<(), AppError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let tmp = dir.join(format!(
      ".{}.sort.tmp",
      path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
    ));
    fs_err::write(&tmp, content).map_err(|e| AppError::Path {
      path: tmp.display().to_string(),
      source: e,
    })?;
    fs_err::rename(&tmp, path).map_err(|e| AppError::Path {
      path: path.display().to_string(),
      source: e,
    })?;
    Ok(())
  }

  fn write_secret(&self, path: &Path, content: &str) -> Result<(), AppError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let tmp = dir.join(format!(
      ".{}.secret.tmp",
      path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
    ));
    write_with_mode(&tmp, content, 0o600).map_err(|e| AppError::Path {
      path: tmp.display().to_string(),
      source: e,
    })?;
    fs_err::rename(&tmp, path).map_err(|e| AppError::Path {
      path: path.display().to_string(),
      source: e,
    })?;
    Ok(())
  }

  fn copy(&self, from: &Path, to: &Path) -> Result<(), AppError> {
    fs_err::copy(from, to)
      .map(|_| ())
      .map_err(|e| AppError::Path {
        path: format!("{} -> {}", from.display(), to.display()),
        source: e,
      })
  }

  fn exists(&self, path: &Path) -> bool {
    path.exists()
  }

  fn create_dir_all(&self, path: &Path) -> Result<(), AppError> {
    fs_err::create_dir_all(path).map_err(|e| AppError::Path {
      path: path.display().to_string(),
      source: e,
    })
  }

  fn read_dir_file_names(&self, dir: &Path) -> Result<Vec<String>, AppError> {
    let mut names = Vec::new();
    // Best-effort listing: per-entry read errors are skipped (flatten)
    // rather than failing the whole listing — it only feeds backup
    // discovery, where a missing name degrades to "no backup found",
    // never to data loss.
    for entry in std::fs::read_dir(dir).map_err(|e| AppError::Path {
      path: dir.display().to_string(),
      source: e,
    })?.flatten() {
      names.push(entry.file_name().to_string_lossy().to_string());
    }
    Ok(names)
  }
}

/// One known config file: its identity, resolved path, and format.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KnownFile {
  /// opencode's `opencode.json`.
  OpenCodeJson,
  /// maki's `providers.toml`.
  MakiProvidersToml,
  /// dsh's `cordis.patch.yml`.
  DshPatchYaml,
}

impl KnownFile {
  /// Every known file, in fleet order.
  #[must_use]
  pub fn all() -> &'static [KnownFile] {
    &[KnownFile::OpenCodeJson, KnownFile::MakiProvidersToml, KnownFile::DshPatchYaml]
  }

  /// The file name relative to its config root.
  #[must_use]
  pub fn file_name(self) -> &'static str {
    match self {
      | KnownFile::OpenCodeJson => "opencode.json",
      | KnownFile::MakiProvidersToml => "providers.toml",
      | KnownFile::DshPatchYaml => "cordis.patch.yml",
    }
  }

  /// The directory root relative to `$HOME`.
  #[must_use]
  pub fn root(self) -> &'static str {
    match self {
      | KnownFile::OpenCodeJson => ".config/opencode",
      | KnownFile::MakiProvidersToml => ".config/maki",
      | KnownFile::DshPatchYaml => ".dsh",
    }
  }

  /// The `AGENT_CONFIGS_*` env var overriding the resolved path.
  #[must_use]
  pub fn env_var(self) -> &'static str {
    match self {
      | KnownFile::OpenCodeJson => "AGENT_CONFIGS_OPENCODE_JSON",
      | KnownFile::MakiProvidersToml => "AGENT_CONFIGS_MAKI_PROVIDERS",
      | KnownFile::DshPatchYaml => "AGENT_CONFIGS_DSH_PATCH",
    }
  }

  /// The format this file is parsed as.
  #[must_use]
  pub fn format(self) -> Format {
    match self {
      | KnownFile::OpenCodeJson => Format::Json,
      | KnownFile::MakiProvidersToml => Format::Toml,
      | KnownFile::DshPatchYaml => Format::Yaml,
    }
  }

  /// Resolve the file path: the `AGENT_CONFIGS_*` env var wins, else
  /// `$HOME/<root>/<file>`.
  ///
  /// # Errors
  /// Fails when `$HOME` is unset and no env override is present.
  pub fn resolve(self) -> Result<PathBuf, AppError> {
    if let Ok(p) = std::env::var(self.env_var())
      && !p.is_empty()
    {
      return Ok(PathBuf::from(p));
    }
    // ok_or builds the error eagerly (no closure): the value is discarded
    // on the happy path, so there is no never-executed error branch
    let home = dirs::home_dir().ok_or(AppError::NotFound("$HOME is not set".into()))?;
    Ok(home.join(self.root()).join(self.file_name()))
  }
}

/// The config file formats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
  /// JSON (opencode).
  Json,
  /// TOML (maki).
  Toml,
  /// YAML (dsh).
  Yaml,
}

impl Format {
  /// Parse text into the value tree, keeping the leading comment block.
  ///
  /// # Errors
  /// Fails with a position-annotated parse message.
  pub fn parse(self, text: &str) -> Result<Val, String> {
    match self {
      | Format::Json => formats::json::parse(text),
      | Format::Toml => formats::toml::parse(text).map(|(v, _)| v),
      | Format::Yaml => formats::yaml::parse(text).map(|(v, _)| v),
    }
  }

  /// Emit the value tree, prepending the given header lines.
  #[must_use]
  pub fn emit(self, v: &Val, header: &str) -> String {
    match self {
      | Format::Json => formats::json::to_pretty(v),
      | Format::Toml => formats::toml::emit(v, header),
      | Format::Yaml => formats::yaml::emit(v, header),
    }
  }
}

/// The result of sorting one file's text.
#[derive(Clone, Debug, PartialEq)]
pub struct SortOutcome {
  /// Whether the emitted text differs from the input.
  pub drifted: bool,
  /// The sorted document (meaningful when `drifted`).
  pub text: String,
}

/// PURE: sort one document's keys recursively and report drift. `path`
/// annotates the parse error.
///
/// # Errors
/// Fails on a parse error of `text`.
pub fn sort_text(format: Format, path: &str, text: &str) -> Result<SortOutcome, AppError> {
  let before = format.parse(text).map_err(|message| AppError::Parse {
    path: path.to_string(),
    message,
  })?;
  let sorted = sort_tree(before);
  let emitted = format.emit(&sorted, &leading_header(text));
  Ok(SortOutcome { drifted: emitted != text, text: emitted })
}

/// PURE: whether two documents are semantically equal (parsed and compared
/// as value trees — key order and formatting are irrelevant).
///
/// # Errors
/// Fails on a parse error of either side.
pub fn texts_equal(format: Format, a: &str, b: &str) -> Result<bool, AppError> {
  let av = format.parse(a).map_err(|message| AppError::Parse {
    path: String::new(),
    message,
  })?;
  let bv = format.parse(b).map_err(|message| AppError::Parse {
    path: String::new(),
    message,
  })?;
  Ok(av == bv)
}

/// PURE: pick the newest `.bak-sort-<stamp>` sibling name for a file name.
///
/// A stamp that reads as `YYYYMMDD-HHMMSS` is compared as the timestamp it
/// is; any other suffix is only a fallback, so a hand-named backup never
/// outranks a clock-stamped one.
#[must_use]
pub fn pick_newest_backup<'a>(names: &'a [String], file_name: &str) -> Option<&'a str> {
  let prefix = format!("{file_name}.bak-sort-");
  let mut best: Option<&str> = None;
  for name in names {
    let Some(suffix) = name.strip_prefix(&prefix) else {
      continue;
    };
    let rank = stamp_rank(suffix);
    let better = match best {
      | None => true,
      | Some(current) => rank > stamp_rank(current),
    };
    if better {
      best = Some(suffix);
    }
  }
  best
}

/// The rank of a backup stamp: a parsed timestamp outranks a plain suffix,
/// and two timestamps compare by their value.
fn stamp_rank(suffix: &str) -> (u8, u64, &str) {
  match parse_stamp(suffix) {
    | Some(value) => (1, value, suffix),
    | None => (0, 0, suffix),
  }
}

/// A `YYYYMMDD-HHMMSS` stamp as a comparable number.
fn parse_stamp(suffix: &str) -> Option<u64> {
  let (date, time) = suffix.split_once('-')?;
  if date.len() != 8 || time.len() != 6 {
    return None;
  }
  if !date.bytes().all(|b| b.is_ascii_digit()) || !time.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  let date = date.parse::<u64>().ok()?;
  let time = time.parse::<u64>().ok()?;
  // the time part needs six digits of headroom, or 23:59:59 of an earlier
  // day would outrank 00:00:01 of a later one
  Some(date * 1_000_000 + time)
}

/// The current UTC timestamp formatted for a backup suffix. Built from
/// the numeric components directly, so formatting cannot fail.
#[must_use]
pub fn backup_stamp() -> String {
  let now = time::OffsetDateTime::now_utc();
  format!(
    "{:04}{:02}{:02}-{:02}{:02}{:02}",
    now.year(),
    u8::from(now.month()),
    now.day(),
    now.hour(),
    now.minute(),
    now.second()
  )
}

/// One sorted file's report line.
#[derive(Clone, Debug, PartialEq)]
pub struct SortReport {
  /// The file.
  pub file: KnownFile,
  /// Whether the sort changed the document.
  pub drifted: bool,
  /// The human note.
  pub note: String,
}

/// One verified file's report line.
#[derive(Clone, Debug, PartialEq)]
pub struct VerifyReport {
  /// The file.
  pub file: KnownFile,
  /// Whether semantics match the backup.
  pub ok: bool,
  /// The human note.
  pub note: String,
}

/// `sort`: parse each file, recursively key-sort, write it back (with an
/// automatic backup) through the port. `check` reports without writing.
///
/// # Errors
/// Propagates I/O and parse errors.
pub fn sort_files(
  fs: &dyn ConfigFs,
  files: &[KnownFile],
  check: bool,
  stamp: &str,
) -> Result<Vec<SortReport>, AppError> {
  let mut report = Vec::new();
  for f in files {
    let src = f.resolve()?;
    if !fs.exists(&src) {
      return Err(AppError::NotFound(src.display().to_string()));
    }
    let original = fs.read_to_string(&src)?;
    let outcome = sort_text(f.format(), &src.display().to_string(), &original)?;
    report.push(SortReport {
      file: *f,
      drifted: outcome.drifted,
      note: if outcome.drifted { "would sort" } else { "already sorted" }.into(),
    });
    if outcome.drifted && !check {
      fs.copy(&src, &backup_path(&src, stamp))?;
      fs.write_atomic(&src, &outcome.text)?;
    }
  }
  Ok(report)
}

/// `verify`: deep-compare each file against its newest backup (or
/// `--against`) through the port — the sort must be semantics-preserving.
///
/// # Errors
/// Propagates I/O and parse errors.
pub fn verify_files(
  fs: &dyn ConfigFs,
  files: &[KnownFile],
  against: Option<&Path>,
) -> Result<Vec<VerifyReport>, AppError> {
  let mut report = Vec::new();
  for f in files {
    let src = f.resolve()?;
    if !fs.exists(&src) {
      return Err(AppError::NotFound(src.display().to_string()));
    }
    let base = match against {
      Some(p) => p.to_path_buf(),
      None => {
        let names =
          fs.read_dir_file_names(src.parent().unwrap_or(Path::new(".")))?;
        let Some(suffix) =
          pick_newest_backup(&names, f.file_name())
        else {
          return Err(AppError::NoBackup(format!(
            "no .bak-sort-* backup for {}; run sort or pass --against",
            src.display()
          )));
        };
        src.with_file_name(format!("{}.bak-sort-{suffix}", f.file_name()))
      }
    };
    let current = fs.read_to_string(&src)?;
    let backup = fs.read_to_string(&base)?;
    let ok = texts_equal(f.format(), &current, &backup)?;
    report.push(VerifyReport {
      file: *f,
      ok,
      note: if ok {
        format!("semantics match {}", base.display())
      } else {
        format!("DRIFT vs {}", base.display())
      },
    });
  }
  Ok(report)
}

/// `backup`: copy each known config through the port.
///
/// # Errors
/// Propagates I/O errors.
pub fn backup_files(
  fs: &dyn ConfigFs,
  files: &[KnownFile],
  stamp: &str,
) -> Result<Vec<(KnownFile, PathBuf)>, AppError> {
  let mut made = Vec::new();
  for f in files {
    let src = f.resolve()?;
    if !fs.exists(&src) {
      return Err(AppError::NotFound(src.display().to_string()));
    }
    let dst = backup_path(&src, stamp);
    fs.copy(&src, &dst)?;
    made.push((*f, dst));
  }
  Ok(made)
}

/// The backup path for a source file and stamp.
#[must_use]
pub fn backup_path(src: &Path, stamp: &str) -> PathBuf {
  let mut name = src
    .file_name()
    .map(|n| n.to_string_lossy().to_string())
    .unwrap_or_default();
  name.push_str(".bak-sort-");
  name.push_str(stamp);
  src.with_file_name(name)
}

fn leading_header(text: &str) -> String {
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

fn sort_tree(v: Val) -> Val {
  match v {
    Val::Table(t) => Val::Table(
      t.into_iter()
        .map(|(k, val)| (k, sort_tree(val)))
        .collect::<BTreeMap<String, Val>>(),
    ),
    Val::Array(items) => Val::Array(items.into_iter().map(sort_tree).collect()),
    other => other,
  }
}

#[cfg(all(feature = "tests_unit", test))]
#[path = "configs/__tests__/configs.spec.rs"]
mod configs_spec;
