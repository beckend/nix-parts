//! The dsh migration run, driven through the mock filesystem port: the
//! run reads the source, the credential store, pi-ai's catalog and the token
//! meter, then writes the patch layer and the credentials document.

use crate::features::configs::MockConfigFs;
use crate::features::migrate::run;
use std::path::Path;

const SOURCE: &str = include_str!("fixtures/dsh/opencode-full.json");
const AUTH: &str = include_str!("fixtures/dsh/opencode-auth.json");
const CREDENTIALS: &str = include_str!("fixtures/dsh/credentials-with-keys.yaml");
const CATALOG: &str = include_str!("fixtures/dsh/install/github-copilot.json");
const METER: &str = include_str!("fixtures/dsh/install/token-meter.js");

/// The mock filesystem the run drives: the source, the credential store,
/// pi-ai's catalog and the token meter.
fn fs() -> MockConfigFs {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("auth.json"))
    .returning(|_| Ok(AUTH.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with(".credentials.yaml"))
    .returning(|_| Ok(CREDENTIALS.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("github-copilot.json"))
    .returning(|_| Ok(CATALOG.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("estimate.js"))
    .returning(|_| Ok(METER.to_string()));
  fs.expect_read_dir_file_names()
    .returning(|_| Ok(vec!["github-copilot.json".into()]));
  fs
}

#[test]
fn the_dsh_run_writes_both_documents_and_backs_them_up() {
  let mut fs = fs();
  fs.expect_exists().returning(|_| true);
  fs.expect_copy().times(2).returning(|_, _| Ok(()));
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(1).returning(|_, _| Ok(()));
  fs.expect_create_dir_all().returning(|_| Ok(()));

  let outcome = run::dsh(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/dsh/cordis.patch.yml"),
    Path::new("/dsh/.credentials.yaml"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/install"),
    "20261222-000000",
    true,
  )
  .expect("migrate dsh");

  assert!(!outcome.providers.is_empty());
  assert!(!outcome.keys.is_empty());
  assert!(outcome.backup.is_some());
  assert!(outcome.credentials_backup.is_some());
}

#[test]
fn the_dsh_run_writes_fresh_documents_when_there_is_nothing_to_back_up() {
  let mut fs = fs();
  fs.expect_exists().returning(|_| false);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(1).returning(|_, _| Ok(()));
  fs.expect_create_dir_all().returning(|_| Ok(()));

  let outcome = run::dsh(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/dsh/cordis.patch.yml"),
    Path::new("/dsh/.credentials.yaml"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/install"),
    "20261222-000000",
    true,
  )
  .expect("migrate dsh");

  assert_eq!(outcome.backup, None);
  assert_eq!(outcome.credentials_backup, None);
}

#[test]
fn the_dsh_run_copes_without_a_credential_store_or_a_catalog() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with(".credentials.yaml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  // the token meter is not installed either
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().ends_with(".js"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  fs.expect_exists().returning(|_| false);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(1).returning(|_, _| Ok(()));
  fs.expect_create_dir_all().returning(|_| Ok(()));

  let outcome = run::dsh(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/dsh/cordis.patch.yml"),
    Path::new("/dsh/.credentials.yaml"),
    None,
    Path::new("/install"),
    "20261222-000000",
    true,
  )
  .expect("migrate dsh");

  assert!(!outcome.providers.is_empty());
}

#[test]
fn the_dsh_install_paths_are_the_ones_the_deno_tool_read() {
  assert_eq!(
    run::catalog_dir(Path::new("/install")),
    std::path::PathBuf::from(
      "/install/node_modules/@earendil-works/pi-ai/dist/providers/data"
    )
  );
  let files = run::token_meter_files(Path::new("/install"));
  assert_eq!(files.len(), 2);
  assert!(files[0].ends_with("lib/types/estimate.js"));
  assert!(files[1].ends_with("lib/index.js"));
}

#[test]
fn the_dsh_run_rescues_the_references_from_a_snapshot() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  // the current credentials document holds no reference
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with(".credentials.yaml"))
    .returning(|_| Ok("records: {}\n".to_string()));
  // the newest snapshot holds one
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().contains(".bak-"))
    .returning(|_| Ok("refs:\n  acme: sk-rescued\n".to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().ends_with(".js"))
    .returning(|_| Ok(METER.to_string()));
  fs.expect_read_dir_file_names()
    .returning(|_| Ok(vec![".credentials.yaml.bak-20261221-000000".into()]));
  fs.expect_exists().returning(|_| false);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(1).returning(|_, _| Ok(()));
  fs.expect_create_dir_all().returning(|_| Ok(()));

  let outcome = run::dsh(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/dsh/cordis.patch.yml"),
    Path::new("/dsh/.credentials.yaml"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/install"),
    "20261222-000000",
    true,
  )
  .expect("migrate dsh");

  // the rescued reference is in the credentials document that was written
  assert!(outcome.keys.iter().any(|key| key.contains("acme")), "{:?}", outcome.keys);
}

#[test]
fn the_dsh_run_copes_with_paths_that_have_no_directory() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with(".credentials.yaml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().ends_with(".js"))
    .returning(|_| Ok(METER.to_string()));
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  fs.expect_exists().returning(|_| false);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(1).returning(|_, _| Ok(()));
  fs.expect_create_dir_all().times(0);

  // a destination and a credentials document without a directory part have
  // no parent to create
  run::dsh(
    &fs,
    Path::new("opencode.json"),
    Path::new("cordis.patch.yml"),
    Path::new(".credentials.yaml"),
    Some(Path::new("auth.json")),
    Path::new("install"),
    "20261222-000000",
    true,
  )
  .expect("migrate dsh");
}

#[test]
fn the_dsh_run_copes_with_a_credentials_path_that_has_no_directory() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().ends_with(".js"))
    .returning(|_| Ok(METER.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.as_os_str() == "/")
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  fs.expect_exists().returning(|_| false);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(1).returning(|_, _| Ok(()));
  // only the destination has a directory to create
  fs.expect_create_dir_all().times(1).returning(|_| Ok(()));

  // the root has no parent to list
  run::dsh(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/dsh/cordis.patch.yml"),
    Path::new("/"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/install"),
    "20261222-000000",
    true,
  )
  .expect("migrate dsh");
}

#[test]
fn the_dsh_run_copes_with_a_credentials_directory_it_cannot_list() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  // the directory cannot be listed, so there are no snapshots to consult
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with(".credentials.yaml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().ends_with(".js"))
    .returning(|_| Ok(METER.to_string()));
  fs.expect_read_dir_file_names()
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_exists().returning(|_| false);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(1).returning(|_, _| Ok(()));
  fs.expect_create_dir_all().returning(|_| Ok(()));

  run::dsh(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/dsh/cordis.patch.yml"),
    Path::new("/dsh/.credentials.yaml"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/install"),
    "20261222-000000",
    true,
  )
  .expect("migrate dsh");
}
