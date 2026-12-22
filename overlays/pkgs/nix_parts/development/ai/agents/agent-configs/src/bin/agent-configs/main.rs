//! The `agent-configs` binary entry point.

use agent_configs::features::cli::Cli;

fn main() -> anyhow::Result<()> {
  let cli = <Cli as clap::Parser>::parse();
  agent_configs::run_with_args(cli)
}
