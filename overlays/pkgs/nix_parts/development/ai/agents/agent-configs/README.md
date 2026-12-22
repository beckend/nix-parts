# agent-configs

AI agent config CLI: rebuild, backup, recursively key-sort, and
semantics-verify the three AI agent config files.

| file | format | tool |
|---|---|---|
| `~/.config/opencode/opencode.json` | JSON | opencode (source of truth) |
| `~/.config/maki/providers.toml` | TOML | maki |
| `~/.dsh/cordis.patch.yml` | YAML | dsh |

## Commands

```sh
agent-configs paths            # print the resolved config paths
agent-configs backup           # copy every config to <file>.bak-sort-<stamp>
agent-configs sort             # recursively key-sort in place (auto-backup first)
agent-configs sort --check     # report drift without writing
agent-configs verify           # deep-compare vs the newest backup (or --against F)
agent-configs migrate          # rebuild EVERY consumer from opencode.json (the default)
agent-configs migrate ___ALL___  # the same, spelled out
agent-configs migrate maki     # rebuild maki's providers.toml only
agent-configs migrate dsh      # rebuild dsh's provider layer only
```

Paths resolve to `$HOME/<root>/<file>` and are overridden by
`AGENT_CONFIGS_OPENCODE_JSON`, `AGENT_CONFIGS_MAKI_PROVIDERS` and
`AGENT_CONFIGS_DSH_PATCH`.

## Migration

`migrate` rebuilds a consumer's configuration from opencode's
`opencode.json` (the source of truth) — the job the deno scripts
`migrate-opencode-to-maki` and `migrate-opencode-to-dsh` used to do. The
port is byte-compatible with them: the same rendering (including the
source's own key order), the same API-key harvesting, the same OAuth
credential mapping, the same backup-before-write, and the same reports.
The generated documents carry the tool's own name in the header, so the
only difference from the deno output is that one line.

```sh
agent-configs migrate                          # everything, default paths
agent-configs migrate maki --destination ~/x/providers.toml
agent-configs migrate dsh --install-dir ~/.cache/dsh/bun/install
```

`--source` and `--auth` are shared by every target (everything is based on
opencode); the per-consumer paths default to `$HOME`-relative locations and
are overridden by `AGENT_CONFIGS_OPENCODE_JSON`, `AGENT_CONFIGS_MAKI_PROVIDERS`,
`AGENT_CONFIGS_DSH_PATCH`, `AGENT_CONFIGS_OPENCODE_AUTH`,
`AGENT_CONFIGS_MAKI_AUTH_DIR`, `AGENT_CONFIGS_DSH_HOME` and
`AGENT_CONFIGS_DSH_INSTALL_DIR`.

Both runs back their destinations up first (`<file>.bak-<stamp>`), and the
generated documents are recursively key-sorted in place — the canonical
form lands on disk in one command, and `sort` afterwards reports "already
sorted". `--no-sort` keeps the renderer's own order instead. The credential
documents are written with mode `0600`.

## Notes

- No serde anywhere: JSON is a hand-rolled parser/emitter (the musli-json
  stack is typed-only and cannot sort arbitrary documents), TOML parses
  through `toml_edit` (non-serde), YAML through `yaml-rust2` (non-serde).
  Emission is deterministic hand-rolled writers; leading comment blocks are
  preserved; object keys are BTreeMap-sorted recursively.
- The migrations rebuild the TOML/YAML from opencode.json, keep the
  source's own key order while rendering, and then recursively key-sort
  the document before writing — so `migrate` alone lands the canonical
  sorted form.

## Tests

`__tests__/*.spec.rs` beside each module, gated behind the `tests_unit`
feature (the crate_verify convention: a plain `cargo build` never opens a
test file):

```sh
nix develop .#agent-configs
cargo test --features tests_all
cargo llvm-cov --lib --features tests_all --summary-only   # 100% lines + functions
```

The config operations are sans-IO: the logic runs against a `ConfigFs`
port (`#[cfg_attr(test, mockall::automock)]`), so the sort/verify/backup
tests drive mockall mocks without touching a filesystem; the `RealFs`
impl is covered separately against real tempdirs, and the `AGENT_CONFIGS_*`
env-override flow is serialized with a process-wide env lock (the overrides
are process-global and every `resolve()` reads them).

100% line and function coverage: unreachable error closures were removed
rather than faked (`ok_or` eager construction, `expect` on grammatically
guaranteed invariants, `flatten()` for the best-effort directory listing);
defensive guards that can only fire on impossible inputs are exercised
through `__testing` shims and `#[should_panic]` tests.

## Development

```sh
nix develop .#agent-configs    # rust toolchain shell (llvm-cov wired)
cargo build && cargo test
```
