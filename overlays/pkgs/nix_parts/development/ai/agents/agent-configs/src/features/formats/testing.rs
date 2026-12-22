//! Test wiring (tests_unit-gated; see cli/testing.rs).

#[cfg(all(feature = "tests_unit", test))]
#[path = "./__tests__/json.spec.rs"]
mod json_spec;

#[cfg(all(feature = "tests_unit", test))]
#[path = "./__tests__/toml.spec.rs"]
mod toml_spec;

#[cfg(all(feature = "tests_unit", test))]
#[path = "./__tests__/yaml.spec.rs"]
mod yaml_spec;

#[cfg(all(feature = "tests_unit", test))]
#[path = "./__tests__/val.spec.rs"]
mod val_spec;
