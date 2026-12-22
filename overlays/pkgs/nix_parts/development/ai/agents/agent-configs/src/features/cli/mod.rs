//! The clap CLI surface and the command execution (the only place that
//! wires the real filesystem port — the logic is sans-IO).

pub mod commands;

use clap::Parser;

/// The `agent-configs` CLI.
#[derive(Parser, Debug)]
#[command(name = "agent-configs", version, about = "AI agent config CLI: backup, recursively key-sort, and verify the opencode, maki and dsh configs", long_about = None)]
pub struct Cli {
  /// The operation to run.
  #[command(subcommand)]
  pub command: commands::Command,
}

#[cfg(test)]
mod testing;
