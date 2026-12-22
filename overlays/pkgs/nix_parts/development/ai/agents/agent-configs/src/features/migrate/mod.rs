//! The migration engine: opencode's configuration (the source of truth) →
//! the consumers' own configuration documents.
//!
//! A Rust port of the deno migration tools
//! (`migrate-opencode-to-maki`, `migrate-opencode-to-dsh`), byte-compatible
//! with what they wrote: the same rendering, the same key harvesting, the
//! same backups and the same report lines. The modules here are pure — the
//! filesystem work happens in [`run`], through the crate's port.

pub mod dsh;
pub mod jsonutil;
pub mod maki;
pub mod ordered;
pub mod run;
pub mod toml_inline;
pub mod yaml_inline;

#[cfg(all(feature = "tests_unit", test))]
#[path = "__tests__/maki.spec.rs"]
mod maki_spec;

#[cfg(all(feature = "tests_unit", test))]
#[path = "__tests__/dsh.spec.rs"]
mod dsh_spec;

#[cfg(all(feature = "tests_unit", test))]
#[path = "__tests__/dsh_run.spec.rs"]
mod dsh_run_spec;

#[cfg(all(feature = "tests_unit", test))]
#[path = "__tests__/run.spec.rs"]
mod run_spec;
