//! The migration runs, driven through the mock filesystem port: the maki
//! run reads the source, harvests the keys in place, backs the destination
//! up, writes the new document and migrates the OAuth credentials.

use crate::features::configs::MockConfigFs;
use crate::features::migrate::run;
use std::path::Path;

const SOURCE: &str = include_str!("fixtures/maki/opencode-full.json");
const AUTH: &str = include_str!("fixtures/maki/opencode-auth.json");
const CATALOG: &str = include_str!("fixtures/dsh/install/github-copilot.json");
const METER: &str = include_str!("fixtures/dsh/install/token-meter.js");

#[test]
fn the_maki_run_writes_the_document_backs_the_old_one_up_and_moves_the_credentials() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("providers.toml"))
    .returning(|_| Ok("[acme]\napi_key = \"sk-old\"\n".to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("auth.json"))
    .returning(|_| Ok(AUTH.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().contains("/state/maki/auth/"))
    .returning(|_| Err(crate::errors::AppError::NotFound("no credential".into())));
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  fs.expect_exists().returning(|_| true);
  fs.expect_create_dir_all().returning(|_| Ok(()));
  // the destination plus every credential file that is about to change
  fs.expect_copy().times(5).returning(|_, _| Ok(()));
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(4).returning(|_, _| Ok(()));

  let outcome = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/cfg/providers.toml"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/state/maki/auth"),
    "20261222-000000",
    true,
  )
  .expect("migrate");

  assert!(!outcome.providers.is_empty());
  // the harvested key plus the one the credential store holds
  assert_eq!(outcome.key_count, 2);
  assert!(outcome.backup.is_some());
  assert_eq!(outcome.credentials.len(), 4);
  assert!(outcome.credentials.iter().all(|(_, changed)| *changed));
}

#[test]
fn the_maki_run_writes_a_fresh_document_when_there_is_nothing_to_back_up() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("providers.toml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  fs.expect_exists().returning(|_| false);
  fs.expect_create_dir_all().returning(|_| Ok(()));
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(0);

  let outcome = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/cfg/providers.toml"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/state/maki/auth"),
    "20261222-000000",
    false,
  )
  .expect("migrate");

  assert_eq!(outcome.backup, None);
  assert_eq!(outcome.key_count, 0);
  assert!(outcome.credentials.is_empty());
}

#[test]
fn the_maki_run_rescues_the_keys_from_the_newest_backup() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  // the destination itself does not parse
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("providers.toml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("corrupt".into())));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().contains(".bak-"))
    .returning(|_| Ok("[acme]\napi_key = \"sk-rescued\"\n".to_string()));
  fs.expect_read_dir_file_names()
    .returning(|_| Ok(vec!["providers.toml.bak-20261221-000000".into()]));
  fs.expect_exists().returning(|_| false);
  fs.expect_create_dir_all().returning(|_| Ok(()));
  fs.expect_copy().times(0);
  // sort=true: the written document is recursively key-sorted
  fs.expect_write_atomic()
    .times(1)
    .withf(|_, content: &str| {
      content.find("api_key").unwrap() < content.find("display_name").unwrap()
    })
    .returning(|_, _| Ok(()));
  fs.expect_write_secret().times(0);

  let outcome = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/cfg/providers.toml"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/state/maki/auth"),
    "20261222-000000",
    true,
  )
  .expect("migrate");

  assert_eq!(outcome.key_count, 1);
}

#[test]
fn the_maki_run_leaves_an_unchanged_credential_file_alone() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("providers.toml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("auth.json"))
    .returning(|_| Ok(AUTH.to_string()));
  // the credential file already holds exactly these bytes
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("copilot.json"))
    .returning(|_| {
      Ok("{\n  \"api_key\": \"gho_test_copilotAccessToken0001\",\n  \"host\": \"hexagon.ghe.com\"\n}\n".to_string())
    });
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().contains("/state/maki/auth/"))
    .returning(|_| Err(crate::errors::AppError::NotFound("no credential".into())));
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  fs.expect_exists().returning(|_| true);
  fs.expect_create_dir_all().returning(|_| Ok(()));
  // the destination plus the three credentials that differ
  fs.expect_copy().times(4).returning(|_, _| Ok(()));
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  // only the three credentials that differ are written
  fs.expect_write_secret().times(3).returning(|_, _| Ok(()));

  let outcome = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/cfg/providers.toml"),
    Some(Path::new("/cfg/auth.json")),
    Path::new("/state/maki/auth"),
    "20261222-000000",
    true,
  )
  .expect("migrate");

  assert!(outcome.credentials.iter().any(|(_, changed)| !*changed));
}

#[test]
fn the_backup_path_carries_the_stamp() {
  let path = run::backup_path(Path::new("/cfg/providers.toml"), "20261222-000000");
  assert_eq!(
    path,
    std::path::PathBuf::from("/cfg/providers.toml.bak-20261222-000000")
  );
}

#[test]
fn the_maki_run_reports_a_source_it_cannot_parse() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok("{not json".to_string()));
  let err = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/cfg/providers.toml"),
    None,
    Path::new("/state/maki/auth"),
    "20261222-000000",
    true,
  )
  .expect_err("parse error");
  assert!(err.to_string().contains("opencode.json"), "{err}");
}

#[test]
fn the_maki_run_writes_a_destination_without_a_parent_directory() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("providers.toml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  fs.expect_exists().returning(|_| false);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(0);

  // a destination without a directory part has no parent to create
  let outcome = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("providers.toml"),
    None,
    Path::new("auth"),
    "20261222-000000",
    true,
  )
  .expect("migrate");
  assert_eq!(outcome.backup, None);
}

#[test]
fn the_maki_run_skips_a_backup_it_cannot_parse() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("providers.toml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  // the newest backup is not valid TOML, the older one carries no key
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().contains("bak-20261222"))
    .returning(|_| Ok("[broken".to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().contains("bak-20261221"))
    .returning(|_| Ok("[acme]\ndisplay_name = \"ACME\"\n".to_string()));
  fs.expect_read_dir_file_names()
    .returning(|_| {
      Ok(vec![
        "providers.toml.bak-20261222-000000".into(),
        "providers.toml.bak-20261221-000000".into(),
      ])
    });
  fs.expect_exists().returning(|_| false);
  fs.expect_create_dir_all().returning(|_| Ok(()));
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(0);

  let outcome = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/cfg/providers.toml"),
    None,
    Path::new("/state/maki/auth"),
    "20261222-000000",
    true,
  )
  .expect("migrate");
  assert_eq!(outcome.key_count, 0);
}

#[test]
fn the_dsh_run_skips_a_credentials_document_it_cannot_parse() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  // the credentials document is not valid YAML
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with(".credentials.yaml"))
    .returning(|_| Ok("refs: [unclosed".to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("github-copilot.json"))
    .returning(|_| Ok(CATALOG.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().ends_with(".js"))
    .returning(|_| Ok(METER.to_string()));
  fs.expect_read_dir_file_names()
    .returning(|_| Ok(vec!["github-copilot.json".into()]));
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
  assert!(!outcome.providers.is_empty());
}

#[test]
fn the_dsh_run_skips_a_catalog_it_cannot_read_or_understand() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with(".credentials.yaml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  // one catalog cannot be read, the other is not a catalog
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("unreadable.json"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("not-a-catalog.json"))
    .returning(|_| Ok("{\"nonsense\": true}".to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("github-copilot.json"))
    .returning(|_| Ok(CATALOG.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().ends_with(".js"))
    .returning(|_| Ok(METER.to_string()));
  fs.expect_read_dir_file_names()
    .returning(|_| {
      Ok(vec![
        "github-copilot.json".into(),
        "unreadable.json".into(),
        "not-a-catalog.json".into(),
      ])
    });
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

#[test]
fn the_dsh_run_reports_a_provider_it_cannot_map() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| {
      Ok(
        "{\"provider\": {\"9lives\": {\"api\": \"https://x.example/v1\", \"models\": {\"m\": {}}}}}"
          .to_string(),
      )
    });
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with(".credentials.yaml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.to_string_lossy().ends_with(".js"))
    .returning(|_| Ok(METER.to_string()));
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  fs.expect_exists().returning(|_| false);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(0);
  fs.expect_write_secret().times(0);

  let err = run::dsh(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/dsh/cordis.patch.yml"),
    Path::new("/dsh/.credentials.yaml"),
    None,
    Path::new("/install"),
    "20261222-000000",
    true,
  )
  .expect_err("unmapped provider");
  assert!(err.to_string().contains("9lives"), "{err}");
}

#[test]
fn the_maki_run_copes_with_a_directory_it_cannot_list() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("providers.toml"))
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  // the directory cannot be listed, so there are no snapshots to rescue
  fs.expect_read_dir_file_names()
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  fs.expect_exists().returning(|_| false);
  fs.expect_create_dir_all().returning(|_| Ok(()));
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(0);

  let outcome = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/cfg/providers.toml"),
    None,
    Path::new("/state/maki/auth"),
    "20261222-000000",
    true,
  )
  .expect("migrate");
  assert_eq!(outcome.key_count, 0);
}

#[test]
fn the_maki_run_copes_with_a_destination_that_has_no_directory() {
  let mut fs = MockConfigFs::new();
  fs.expect_read_to_string()
    .withf(|p: &Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(SOURCE.to_string()));
  fs.expect_read_to_string()
    .withf(|p: &Path| p.as_os_str() == "/")
    .returning(|_| Err(crate::errors::AppError::NotFound("gone".into())));
  // a destination without a directory part is never listed
  fs.expect_exists().returning(|_| false);
  fs.expect_create_dir_all().times(0);
  fs.expect_copy().times(0);
  fs.expect_write_atomic().times(1).returning(|_, _| Ok(()));
  fs.expect_write_secret().times(0);

  let outcome = run::maki(
    &fs,
    Path::new("/cfg/opencode.json"),
    Path::new("/"),
    None,
    Path::new("/state/maki/auth"),
    "20261222-000000",
    true,
  )
  .expect("migrate");
  assert_eq!(outcome.backup, None);
}
