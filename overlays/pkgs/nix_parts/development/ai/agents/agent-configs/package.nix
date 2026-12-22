# agent-configs — AI agent config CLI (opencode / maki / dsh).
#
# Rust implementation following the repository CLI conventions. The three
# known configs are opencode's opencode.json (JSON), maki's providers.toml
# (TOML) and dsh's cordis.patch.yml (YAML); the CLI backs them up,
# recursively key-sorts them in place (with an automatic backup), and
# verifies the sort was semantics-preserving by deep-comparing against the
# newest backup. Parsing is serde-free: JSON is a hand-rolled parser/emitter
# (the musli-json stack is typed-only and cannot sort arbitrary documents),
# TOML parses through toml_edit, YAML through yaml-rust2; all emission is
# deterministic hand-rolled writers.
{
  lib,
  makeRustPlatform,
  rust-bin,
}:

let
  # The scoped platform over rust-overlay's latest stable minimal
  # toolchain (the maki package's pattern, inlined).
  agent-configs-rust-platform = makeRustPlatform {
    rustc = rust-bin.stable.latest.minimal;
    cargo = rust-bin.stable.latest.minimal;
  };
in

agent-configs-rust-platform.buildRustPackage {
  pname = "agent-configs";
  version = "0.1.0";

  src = ./.;

  cargoLock.lockFile = ./Cargo.lock;

  doCheck = false;

  meta = with lib; {
    description = "AI agent config CLI: backup, recursively key-sort, and verify the opencode, maki and dsh configs";
    longDescription = ''
      Backs up, recursively key-sorts, and semantics-verifies the three AI
      agent config files: opencode's opencode.json, maki's providers.toml
      and dsh's cordis.patch.yml. Parses serde-free (hand-rolled JSON,
      toml_edit for TOML, yaml-rust2 for YAML) and emits deterministic
      sorted documents with the leading comment blocks preserved. Paths can
      be overridden with AGENT_CONFIGS_OPENCODE_JSON,
      AGENT_CONFIGS_MAKI_PROVIDERS and AGENT_CONFIGS_DSH_PATCH.
    '';
    mainProgram = "agent-configs";
    license = licenses.mit;
    platforms = platforms.linux;
    maintainers = [ ];
  };
}
