//! Test wiring (tests_unit-gated; see cli/testing.rs).

#[cfg(all(feature = "tests_unit", test))]
#[path = "./__tests__/configs.spec.rs"]
mod configs_spec;
