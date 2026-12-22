//! `agent-configs` library.
//!
//! AI agent config CLI: backup, recursively key-sort, and verify the three
//! AI agent config files (opencode's `opencode.json`, maki's
//! `providers.toml`, dsh's `cordis.patch.yml`). See [`features`] for the CLI
//! and the per-format sort/verify implementation.

pub mod errors;
pub mod features;

use crate::features::cli::{Cli, commands::execute_cli};

/// Run the CLI with pre-parsed arguments.
///
/// # Errors
/// Returns an error if the selected command fails.
pub fn run_with_args(args: Cli) -> anyhow::Result<()> {
  execute_cli(args)
}

mod production {
  //! Production dependency imports for the library root.
  use ::{anyhow as _, clap as _, dirs as _, fs_err as _, thiserror as _, time as _};
}

#[cfg(test)]
pub(crate) mod dev_dependencies {
  //! Development dependency marker module for library tests.
  use ::{tempfile as _};
}
