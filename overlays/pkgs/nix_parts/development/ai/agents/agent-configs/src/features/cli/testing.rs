//! Test wiring: each `__tests__` module is reachable only through a
//! `tests_unit`-gated `#[path]` include, so a plain `cargo build` never
//! opens a test file (the crate_verify convention).

#[cfg(all(feature = "tests_unit", test))]
#[path = "./__tests__/commands.spec.rs"]
mod commands_spec;
