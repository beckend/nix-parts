//! The subcommands and their execution.

use crate::errors::AppError;
use crate::features::configs::{self, KnownFile, RealFs};
use clap::Subcommand;
use std::path::{Path, PathBuf};

/// The subcommands.
#[derive(Subcommand, Debug)]
pub enum Command {
  /// Copy every known config to `<file>.bak-sort-<stamp>`.
  Backup {
    /// Override the timestamp stamp (default: UTC `YYYYmmdd-HHMMSS`).
    #[arg(long)]
    stamp: Option<String>,
  },
  /// Rebuild the consumers' configs from opencode's source of truth.
  /// With no target, every consumer is rebuilt.
  Migrate {
    /// The opencode source of truth (default: `~/.config/opencode/opencode.json`).
    #[arg(long)]
    source: Option<PathBuf>,
    /// The opencode credential store (default: `~/.local/share/opencode/auth.json`).
    #[arg(long)]
    auth: Option<PathBuf>,
    /// Leave the generated documents in the renderer's own order instead of
    /// recursively sorting their keys.
    #[arg(long)]
    no_sort: bool,
    /// Which consumer to rebuild (default: `___ALL___`).
    #[command(subcommand)]
    target: Option<MigrateTarget>,
  },
  /// Recursively key-sort every known config in place (with a backup).
  /// `--check` reports what would change without writing.
  Sort {
    /// Report drift without writing.
    #[arg(long)]
    check: bool,
    /// Only these files (repeatable: opencode | maki | dsh).
    #[arg(long)]
    only: Vec<String>,
  },
  /// Deep-compare each config against its newest backup (or `--against`):
  /// the sort must be semantics-preserving.
  Verify {
    /// Compare against this explicit file instead of the newest backup.
    #[arg(long)]
    against: Option<PathBuf>,
    /// Only these files (repeatable: opencode | maki | dsh).
    #[arg(long)]
    only: Vec<String>,
  },
  /// Print the resolved config paths.
  Paths,
}

/// Which consumer's configuration to rebuild. Everything is based on
/// opencode: the source and the credential store are shared.
#[derive(Subcommand, Debug)]
pub enum MigrateTarget {
  /// Rebuild maki's `providers.toml` and migrate its OAuth credentials.
  Maki {
    /// The document to write (default: `~/.config/maki/providers.toml`).
    #[arg(long)]
    destination: Option<PathBuf>,
    /// The maki auth store (default: `$XDG_STATE_HOME/maki/auth`).
    #[arg(long)]
    auth_dir: Option<PathBuf>,
  },
  /// Rebuild dsh's provider layer and its credentials document.
  Dsh {
    /// The patch layer to write (default: `$DSH_HOME/cordis.patch.yml`).
    #[arg(long)]
    destination: Option<PathBuf>,
    /// The dsh home that holds the credentials document (default: `$DSH_HOME`).
    #[arg(long)]
    auth_dir: Option<PathBuf>,
    /// The dsh install tree, read for pi-ai's catalogs and the token meter.
    #[arg(long)]
    install_dir: Option<PathBuf>,
  },
  /// Rebuild every consumer (maki + dsh).
  #[command(name = "___ALL___")]
  All,
}

/// The user's home directory.
fn home() -> Option<PathBuf> {
  dirs::home_dir()
}

/// The env var overriding opencode's credential store.
const AUTH_ENV: &str = "AGENT_CONFIGS_OPENCODE_AUTH";
/// The env var overriding maki's auth store.
const MAKI_AUTH_DIR_ENV: &str = "AGENT_CONFIGS_MAKI_AUTH_DIR";
/// The env var overriding dsh's home.
const DSH_HOME_ENV: &str = "AGENT_CONFIGS_DSH_HOME";
/// The env var overriding the dsh install tree.
const DSH_INSTALL_DIR_ENV: &str = "AGENT_CONFIGS_DSH_INSTALL_DIR";

/// An env override, when it is set.
fn env_path(name: &str) -> Option<PathBuf> {
  std::env::var_os(name)
    .map(PathBuf::from)
    .filter(|path| !path.as_os_str().is_empty())
}

/// opencode's source of truth.
///
/// # Errors
/// Fails when the home directory is unknown.
pub fn default_opencode_source() -> Result<PathBuf, AppError> {
  KnownFile::OpenCodeJson.resolve()
}

/// opencode's credential store.
pub fn default_opencode_auth() -> PathBuf {
  let home = home().unwrap_or_default();
  env_path(AUTH_ENV).unwrap_or_else(|| home.join(".local/share/opencode/auth.json"))
}

/// maki's provider document.
///
/// # Errors
/// Fails when the home directory is unknown.
pub fn default_maki_providers() -> Result<PathBuf, AppError> {
  KnownFile::MakiProvidersToml.resolve()
}

/// maki's auth store (state dir, not data dir).
pub fn default_maki_auth_dir() -> PathBuf {
  let home = home().unwrap_or_default();
  env_path(MAKI_AUTH_DIR_ENV).unwrap_or_else(|| {
    let base = std::env::var_os("XDG_STATE_HOME")
      .map(PathBuf::from)
      .or_else(|| Some(home.join(".local/state")));
    base.map(|b| b.join("maki/auth")).unwrap_or_default()
  })
}

/// dsh's home: `$DSH_HOME` when set, else the patch layer's directory.
///
/// # Errors
/// Fails when the home directory is unknown.
pub fn default_dsh_home() -> Result<PathBuf, AppError> {
  let home = env_path(DSH_HOME_ENV).unwrap_or_else(|| {
    std::env::var_os("DSH_HOME")
      .map(PathBuf::from)
      .filter(|p| !p.as_os_str().is_empty())
      .or_else(|| KnownFile::DshPatchYaml.resolve().ok().and_then(|p| {
        p.parent().map(Path::to_path_buf)
      }))
      .unwrap_or_default()
  });
  Ok(home)
}

/// The dsh install tree, read for pi-ai's catalogs and the token meter.
pub fn default_dsh_install_dir() -> PathBuf {
  let home = home().unwrap_or_default();
  env_path(DSH_INSTALL_DIR_ENV).unwrap_or_else(|| {
    let base = std::env::var_os("XDG_CACHE_HOME")
      .map(PathBuf::from)
      .or_else(|| Some(home.join(".cache")));
    base
      .map(|b| b.join("dsh/bun/install"))
      .unwrap_or_default()
  })
}

/// Dispatch a parsed CLI.
///
/// # Errors
/// Propagates every operation error.
pub fn execute_cli(cli: crate::features::cli::Cli) -> anyhow::Result<()> {
  match &cli.command {
    | Command::Backup { stamp } => {
      let stamp =
        stamp.clone().unwrap_or_else(configs::backup_stamp);
      let fs = RealFs;
      for (f, dst) in configs::backup_files(&fs, KnownFile::all(), &stamp)? {
        println!("backed up {} -> {}", f.file_name(), dst.display());
      }
      Ok(())
    }
    | Command::Migrate { source, auth, no_sort, target } => {
      let fs = RealFs;
      let stamp = configs::backup_stamp();
      let source = match source.clone() {
        | Some(path) => path,
        | None => default_opencode_source()?,
      };
      let auth = auth.clone().unwrap_or_else(default_opencode_auth);
      match target {
        | Some(MigrateTarget::Maki { destination, auth_dir }) => {
          let destination = match destination.clone() {
            | Some(path) => path,
            | None => default_maki_providers()?,
          };
          let auth_dir = auth_dir.clone().unwrap_or_else(default_maki_auth_dir);
          let outcome = crate::features::migrate::run::maki(
            &fs,
            &source,
            &destination,
            Some(&auth),
            &auth_dir,
            &stamp,
            !no_sort,
          )?;
          report_maki(&destination, &outcome);
        }
        | Some(MigrateTarget::Dsh {
          destination,
          auth_dir,
          install_dir,
        }) => {
          let auth_dir = match auth_dir.clone() {
            | Some(path) => path,
            | None => default_dsh_home()?,
          };
          let destination = destination
            .clone()
            .unwrap_or_else(|| auth_dir.join("cordis.patch.yml"));
          let credentials = auth_dir.join(".credentials.yaml");
          let install_dir = install_dir.clone().unwrap_or_else(default_dsh_install_dir);
          let outcome = crate::features::migrate::run::dsh(
            &fs,
            &source,
            &destination,
            &credentials,
            Some(&auth),
            &install_dir,
            &stamp,
            !no_sort,
          )?;
          report_dsh(&destination, &credentials, &outcome);
        }
        | Some(MigrateTarget::All) | None => {
          let maki_destination = default_maki_providers()?;
          let auth_dir = default_maki_auth_dir();
          let outcome = crate::features::migrate::run::maki(
            &fs,
            &source,
            &maki_destination,
            Some(&auth),
            &auth_dir,
            &stamp,
            !no_sort,
          )?;
          report_maki(&maki_destination, &outcome);

          let dsh_home = default_dsh_home()?;
          let destination = dsh_home.join("cordis.patch.yml");
          let credentials = dsh_home.join(".credentials.yaml");
          let install_dir = default_dsh_install_dir();
          let outcome = crate::features::migrate::run::dsh(
            &fs,
            &source,
            &destination,
            &credentials,
            Some(&auth),
            &install_dir,
            &stamp,
            !no_sort,
          )?;
          report_dsh(&destination, &credentials, &outcome);
        }
      }
      Ok(())
    }
    | Command::Sort { check, only } => {
      let fs = RealFs;
      let stamp = configs::backup_stamp();
      for report in configs::sort_files(&fs, &select(only)?, *check, &stamp)? {
        let state = if report.drifted && *check { "would sort" } else { &report.note };
        println!("{}: {}", report.file.file_name(), state);
      }
      Ok(())
    }
    | Command::Verify { against, only } => {
      let fs = RealFs;
      let mut ok = true;
      for report in configs::verify_files(&fs, &select(only)?, against.as_deref())? {
        if !report.ok {
          ok = false;
        }
        println!("{}: {}", report.file.file_name(), report.note);
      }
      if !ok {
        anyhow::bail!("semantic drift detected");
      }
      Ok(())
    }
    | Command::Paths => {
      for f in KnownFile::all() {
        let p = f.resolve()?;
        println!("{}: {}", f.file_name(), p.display());
      }
      Ok(())
    }
  }
}

/// Resolve  selectors (opencode | maki | dsh, or full file names)
/// to the known files. An empty list selects everything.
///
/// # Errors
/// Fails on an unknown selector.
pub fn select(only: &[String]) -> anyhow::Result<Vec<KnownFile>> {
  if only.is_empty() {
    return Ok(KnownFile::all().to_vec());
  }
  only
    .iter()
    .map(|name| {
      KnownFile::all()
        .iter()
        .copied()
        .find(|f| {
          name.eq_ignore_ascii_case(f.file_name())
            || name.eq_ignore_ascii_case(
              f.root().split('/').last().unwrap_or(f.root()).trim_start_matches('.'),
            )
            || f.file_name().ends_with(name.as_str())
        })
        .ok_or_else(|| anyhow::anyhow!("unknown file selector: {name} (use opencode | maki | dsh)"))
    })
    .collect()
}

/// Print what one maki migration run did.
fn report_maki(destination: &Path, outcome: &crate::features::migrate::run::MakiOutcome) {
  if let Some(backup) = &outcome.backup {
    println!("backed up {} -> {}", destination.display(), backup.display());
  }
  println!(
    "wrote {} ({} providers, {} api keys)",
    destination.display(),
    outcome.providers.len(),
    outcome.key_count
  );
  for (path, changed) in &outcome.credentials {
    if *changed {
      println!("migrated {}", path.display());
    } else {
      println!("unchanged {}", path.display());
    }
  }
}

/// Print what one dsh migration run did.
fn report_dsh(
  destination: &Path,
  credentials: &Path,
  outcome: &crate::features::migrate::run::DshOutcome,
) {
  if let Some(backup) = &outcome.backup {
    println!("backed up {} -> {}", destination.display(), backup.display());
  }
  if let Some(backup) = &outcome.credentials_backup {
    println!("backed up {} -> {}", credentials.display(), backup.display());
  }
  println!(
    "wrote {} ({} providers, {} credentials, {} records)",
    destination.display(),
    outcome.providers.len(),
    outcome.keys.len(),
    outcome.records.len()
  );
  println!(
    "wrote {} ({} credentials, {} records)",
    credentials.display(),
    outcome.keys.len(),
    outcome.records.len()
  );
  for line in &outcome.report {
    println!("{line}");
  }
}
