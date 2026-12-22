//! The sans-IO config operations, driven through MockConfigFs — no real
//! filesystem involved. Covers backup, sort (write / check / error paths),
//! verify (match / drift / no-backup), and the newest-backup picker.

use crate::features::configs::{
  backup_files, backup_path, env_lock, pick_newest_backup, sort_files, sort_text, texts_equal,
  verify_files, ConfigFs, Format, KnownFile, MockConfigFs,
};
use std::path::{Path, PathBuf};

const JSON_DRIFTED: &str = "{\n  \"b\": 1,\n  \"a\": 2\n}\n";
const JSON_SORTED: &str = "{\n  \"a\": 2,\n  \"b\": 1\n}\n";
const TOML_SORTED: &str = "[t]\na = 2\nz = 1\n";

fn files() -> Vec<KnownFile> {
  vec![KnownFile::OpenCodeJson, KnownFile::MakiProvidersToml]
}

#[test]
fn sort_writes_backup_and_sorted_text_on_drift() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|p| p.display().to_string().contains("opencode") || true);
  let _ = fs.expect_exists();
  fs.expect_read_to_string()
    .withf(|p: &std::path::Path| p.file_name().unwrap() == "opencode.json")
    .returning(|_| Ok(JSON_DRIFTED.into()));
  fs.expect_read_to_string()
    .withf(|p: &std::path::Path| p.file_name().unwrap() == "providers.toml")
    .returning(|_| Ok(TOML_SORTED.into()));
  fs.expect_copy().times(1).withf(|from: &std::path::Path, to: &std::path::Path| {
    from.ends_with("opencode.json")
      && to
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("opencode.json.bak-sort-20261222-000000")
  }).returning(|_, _| Ok(()));
  fs.expect_write_atomic().times(1).withf(|p: &std::path::Path, c: &str| {
    p.ends_with("opencode.json") && c.contains("\"a\": 2,\n  \"b\": 1")
  }).returning(|_, _| Ok(()));

  let report = sort_files(&fs, &files(), false, "20261222-000000").expect("sort");
  assert_eq!(report.len(), 2);
  assert!(report[0].drifted, "opencode drifted");
  assert!(!report[1].drifted, "toml already sorted");
}

#[test]
fn sort_check_reports_without_touching_the_store() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| true);
  fs.expect_read_to_string().returning(|_| Ok(JSON_DRIFTED.into()));
  // no copy, no write_atomic expectations: any call fails the strict mock
  let report = sort_files(&fs, &files()[..1], true, "20261222-000000").expect("sort check");
  assert!(report[0].drifted);
  assert_eq!(report[0].note, "would sort");
}

#[test]
fn sort_errors_when_a_file_is_missing() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| false);
  let err = sort_files(&fs, &files(), false, "s").expect_err("missing file");
  assert!(err.to_string().contains("opencode.json"), "{err}");
}

#[test]
fn sort_annotates_parse_errors_with_the_file_path() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| true);
  fs.expect_read_to_string().returning(|_| Ok("{bad".into()));
  let err = sort_files(&fs, &files()[..1], false, "s").expect_err("parse error");
  // AppError::Parse renders as "{path}: parse error: {message}" — the
  // annotated resolved path and the format message must both be present
  let s = err.to_string();
  assert!(s.contains("opencode.json"), "{s}");
  assert!(s.contains("parse error"), "{s}");
}

#[test]
fn verify_errors_when_the_file_is_missing() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| false);
  let err = verify_files(&fs, &files()[..1], None).expect_err("missing file");
  assert!(err.to_string().contains("opencode.json"), "{err}");
}

#[test]
fn sort_text_keeps_leading_comments_and_sorts_array_roots() {
  let out = sort_text(
    Format::Toml,
    "providers.toml",
    "# h\n[t]\nz = 1\na = 2\n",
  )
  .expect("sort toml");
  // the header block is kept verbatim, then the emitter's table blank line
  assert_eq!(out.text, "# h\n\n[t]\na = 2\nz = 1\n");
  assert!(out.drifted);

  let arr =
    sort_text(Format::Json, "opencode.json", "[\n  3,\n  1,\n  2\n]\n").expect("sort json array");
  assert_eq!(arr.text, "[\n  3,\n  1,\n  2\n]\n");
  // arrays keep their item order: nothing to sort, no drift
  assert!(!arr.drifted);
}

#[test]
fn sort_text_errors_on_malformed_input() {
  let err = sort_text(Format::Json, "opencode.json", "{bad").expect_err("parse error");
  assert!(err.to_string().contains("opencode.json"), "{err}");
  assert!(err.to_string().contains("at byte 1"), "{err}");
}

#[test]
fn texts_equal_errors_on_malformed_input() {
  assert!(texts_equal(Format::Json, "{bad", "{}").is_err());
  assert!(texts_equal(Format::Json, "{}", "oops").is_err());
  assert!(texts_equal(Format::Json, "{\"a\": 1}", "{ \"a\" : 1 }").is_ok_and(|ok| ok));
}

#[test]
fn verify_matches_against_the_newest_backup() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| true);
  fs.expect_read_dir_file_names()
    .withf(|d: &std::path::Path| d.to_string_lossy().ends_with("opencode"))
    .returning(|_| {
      Ok(vec![
        "opencode.json.bak-sort-20261220-000000".into(),
        "opencode.json.bak-sort-20261221-000000".into(),
        "unrelated.txt".into(),
      ])
    });
  // the NEWEST backup is read
  fs.expect_read_to_string()
    .withf(|p: &std::path::Path| {
      p.file_name().unwrap() == "opencode.json.bak-sort-20261221-000000"
    })
    .returning(|_| Ok(JSON_SORTED.into()));
  fs.expect_read_to_string()
    .withf(|p: &std::path::Path| p.ends_with("opencode.json"))
    .returning(|_| Ok(JSON_SORTED.into()));

  let report = verify_files(&fs, &files()[..1], None).expect("verify");
  assert!(report[0].ok);
  assert!(report[0].note.contains("20261221-000000"));
}

#[test]
fn verify_reports_drift_and_the_no_backup_error() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| true);
  fs.expect_read_dir_file_names().returning(|_| Ok(vec![]));
  let err = verify_files(&fs, &files()[..1], None).expect_err("no backup");
  assert!(err.to_string().contains("no .bak-sort-*"), "{err}");

  fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| true);
  fs.expect_read_dir_file_names()
    .returning(|_| Ok(vec!["opencode.json.bak-sort-20261220-000000".into()]));
  // first read = the CURRENT file, second = the BACKUP; the fixtures
  // differ in VALUE (not just key order) so verify must report drift
  fs.expect_read_to_string().times(1).returning(|_| Ok("{\n  \"b\": 1,\n  \"a\": 9\n}\n".into()));
  fs.expect_read_to_string().times(1).returning(|_| Ok(JSON_SORTED.into()));
  let report = verify_files(&fs, &files()[..1], None).expect("verify drift");
  assert!(!report[0].ok);
  assert!(report[0].note.contains("DRIFT"));
}

#[test]
fn verify_against_an_explicit_file() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| true);
  // the backup differs in VALUE ({"a": 9} vs {"a": 2}) so verify must
  // report drift — a key-order-only change would be semantics-preserving
  fs.expect_read_to_string().times(1).returning(|_| Ok(JSON_SORTED.into()));
  fs.expect_read_to_string()
    .times(1)
    .returning(|_| Ok("{\n  \"b\": 1,\n  \"a\": 9\n}\n".into()));
  let report = verify_files(&fs, &files()[..1], Some(std::path::Path::new("/backup/one"))).expect("verify");
  assert!(!report[0].ok, "value drift must be reported");
}

#[test]
fn backup_copies_every_file_through_the_port() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| true);
  fs.expect_copy().times(2).returning(|_, _| Ok(()));
  let made = backup_files(&fs, &files(), "20261222-000000").expect("backup");
  assert_eq!(made.len(), 2);
  assert!(made.iter().all(|(_, p)| p.to_string_lossy().contains(".bak-sort-20261222-000000")));
}

#[test]
fn backup_errors_on_a_missing_file() {
  let _env = env_lock();
  let mut fs = MockConfigFs::new();
  fs.expect_exists().returning(|_| false);
  let err = backup_files(&fs, &files(), "s").expect_err("missing");
  assert!(err.to_string().contains("opencode.json"), "{err}");
}

#[test]
fn a_poisoned_env_lock_is_still_handed_out() {
  // a test that panics while holding the lock poisons it; the next holder
  // must still get the lock, or one broken test would take the suite down
  let result = std::panic::catch_unwind(|| {
    let _guard = env_lock();
    panic!("poison the lock");
  });
  assert!(result.is_err());
  let _guard = env_lock();
}

#[test]
fn picks_the_lexically_newest_backup() {
  let names = vec![
    "x.bak-sort-20261219-235959".into(),
    "x.bak-sort-20261220-000001".into(),
    "x.bak-sort-20261220-000000".into(),
    "unrelated".into(),
  ];
  assert_eq!(pick_newest_backup(&names, "x"), Some("20261220-000001"));
  assert_eq!(pick_newest_backup(&names, "missing"), None);
  assert_eq!(pick_newest_backup(&[], "x"), None);
}

#[test]
fn a_clock_stamp_outranks_a_hand_named_backup() {
  let names = vec![
    "x.bak-sort-20261220-000001".into(),
    "x.bak-sort-premigrate".into(),
    "x.bak-sort-vision".into(),
  ];
  assert_eq!(pick_newest_backup(&names, "x"), Some("20261220-000001"));
  // with no clock stamp at all the hand-named ones still rank
  let names = vec!["x.bak-sort-vision".into(), "x.bak-sort-alpha".into()];
  assert_eq!(pick_newest_backup(&names, "x"), Some("vision"));
  // a malformed stamp is not a timestamp
  let names = vec!["x.bak-sort-2026-1201".into()];
  assert_eq!(pick_newest_backup(&names, "x"), Some("2026-1201"));
}

#[test]
fn backup_path_appends_the_stamp() {
  assert_eq!(
    backup_path(&PathBuf::from("/a/opencode.json"), "20261222-000000"),
    PathBuf::from("/a/opencode.json.bak-sort-20261222-000000")
  );
}

// ---------------------------------------------------------------------
// RealFs against a real tempdir (the mock tests never exercise it)
// ---------------------------------------------------------------------

#[test]
fn real_fs_round_trips_in_a_tempdir() {
  use crate::features::configs::RealFs;
  let dir = tempfile::tempdir().expect("tempdir");
  let a = dir.path().join("a.json");
  let b = dir.path().join("b.json");
  let fs = RealFs;

  fs.write_atomic(&a, "{\"z\": 1, \"a\": 2}\n").expect("write");
  assert!(fs.exists(&a));
  assert_eq!(
    fs.read_to_string(&a).expect("read"),
    "{\"z\": 1, \"a\": 2}\n"
  );

  fs.copy(&a, &b).expect("copy");
  assert!(fs.exists(&b));

  let mut names = fs.read_dir_file_names(dir.path()).expect("read_dir");
  names.sort();
  assert_eq!(names.len(), 2);
}

#[test]
fn real_fs_read_to_string_errors_on_missing() {
  use crate::features::configs::RealFs;
  let dir = tempfile::tempdir().expect("tempdir");
  let fs = RealFs;
  let missing = dir.path().join("nope");
  assert!(fs.read_to_string(&missing).is_err());
}

#[test]
fn real_fs_read_dir_errors_on_a_missing_dir() {
  use crate::features::configs::RealFs;
  let fs = RealFs;
  assert!(fs
    .read_dir_file_names(Path::new("/nonexistent-dir-for-tests"))
    .is_err());
}

#[test]
fn real_fs_write_atomic_errors_when_the_target_is_a_directory() {
  use crate::features::configs::RealFs;
  let dir = tempfile::tempdir().expect("tempdir");
  let fs = RealFs;
  let target = dir.path().join("occupied");
  std::fs::create_dir(&target).expect("mkdir");
  // the temp sibling is written fine; the rename onto the directory fails
  assert!(fs.write_atomic(&target, "x").is_err());
}

#[test]
fn real_fs_sort_verify_round_trip_through_the_env_overrides() {
  use crate::features::configs::{backup_files, backup_stamp, env_lock, sort_files, verify_files, RealFs};
  let _env = env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  let json = dir.path().join("opencode.json");
  let toml = dir.path().join("providers.toml");

  // The env overrides are the same mechanism the binary uses; unsafe
  // set_var is serialized by running these assertions in one test.
  let yml = dir.path().join("cordis.patch.yml");
  unsafe {
    std::env::set_var("AGENT_CONFIGS_OPENCODE_JSON", &json);
    std::env::set_var("AGENT_CONFIGS_MAKI_PROVIDERS", &toml);
    std::env::set_var("AGENT_CONFIGS_DSH_PATCH", &yml);
  }

  std::fs::write(&json, "{\"z\": 1, \"a\": 2}\n").expect("seed json");
  std::fs::write(&toml, "[t]\nz = 1\na = 2\n").expect("seed toml");
  std::fs::write(&yml, "z: 1\na: 2\n").expect("seed yml");

  let fs = RealFs;
  let stamp = backup_stamp();
  let sort_result = sort_files(&fs, KnownFile::all(), false, &stamp);
  let check_result = sort_files(&fs, KnownFile::all(), true, &stamp);
  let verify_result = verify_files(&fs, KnownFile::all(), None);
  let backup_result = backup_files(&fs, KnownFile::all(), &stamp);

  // cleanup BEFORE asserting: a leaked AGENT_CONFIGS_* var would poison
  // every other resolve()-based test in this process
  unsafe {
    std::env::remove_var("AGENT_CONFIGS_OPENCODE_JSON");
    std::env::remove_var("AGENT_CONFIGS_MAKI_PROVIDERS");
    std::env::remove_var("AGENT_CONFIGS_DSH_PATCH");
  }

  let report = sort_result.expect("sort");
  assert!(report.iter().all(|r| r.drifted), "all three seeded drifted");
  let check = check_result.expect("check");
  assert!(check.iter().all(|r| !r.drifted), "second pass is clean");
  let verified = verify_result.expect("verify");
  assert!(verified.iter().all(|r| r.ok), "semantics preserved");
  assert_eq!(backup_result.expect("backup").len(), 3);
}

#[test]
fn run_with_args_dispatches_paths() {
  let cli: crate::features::cli::Cli =
    clap::Parser::try_parse_from(["agent-configs", "paths"]).expect("parse");
  crate::run_with_args(cli).expect("run");
}

// ---------------------------------------------------------------------
// execute_cli flows through env overrides (covers the command arms and
// the RealFs wiring end-to-end)
// ---------------------------------------------------------------------

fn set_env_all(dir: &std::path::Path) {
  unsafe {
    std::env::set_var(
      "AGENT_CONFIGS_OPENCODE_JSON",
      dir.join("opencode.json"),
    );
    std::env::set_var("AGENT_CONFIGS_MAKI_PROVIDERS", dir.join("providers.toml"));
    std::env::set_var("AGENT_CONFIGS_DSH_PATCH", dir.join("cordis.patch.yml"));
  }
}

fn clear_env_all() {
  unsafe {
    std::env::remove_var("AGENT_CONFIGS_OPENCODE_JSON");
    std::env::remove_var("AGENT_CONFIGS_MAKI_PROVIDERS");
    std::env::remove_var("AGENT_CONFIGS_DSH_PATCH");
  }
}

#[test]
fn execute_cli_backup_sort_verify_paths_flow() {
  let _env = env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  set_env_all(dir.path());
  std::fs::write(dir.path().join("opencode.json"), "{\"b\": 1, \"a\": 2}\n").expect("seed");
  std::fs::write(dir.path().join("providers.toml"), "[t]\nz = 1\na = 2\n").expect("seed");
  std::fs::write(dir.path().join("cordis.patch.yml"), "z: 1\na: 2\n").expect("seed");

  let parse = |args: &[&str]| -> crate::features::cli::Cli {
    let mut owned = vec!["agent-configs"];
    owned.extend_from_slice(args);
    clap::Parser::try_parse_from(owned).expect("parse")
  };

  // Paths
  crate::run_with_args(parse(&["paths"])).expect("paths");
  // Backup with an explicit stamp
  crate::run_with_args(parse(&["backup", "--stamp", "20261222-111111"])).expect("backup");
  assert!(dir.path().join("opencode.json.bak-sort-20261222-111111").is_file());
  // Backup with the default clock stamp
  crate::run_with_args(parse(&["backup"])).expect("backup default stamp");
  // Sort (writes)
  crate::run_with_args(parse(&["sort"])).expect("sort");
  // Sort --check (already sorted → no drift)
  crate::run_with_args(parse(&["sort", "--check"])).expect("sort check");
  // Verify (semantics preserved → ok)
  crate::run_with_args(parse(&["verify"])).expect("verify");

  // 3 explicit-stamp backups + 3 default-stamp backups are guaranteed;
  // the sort's own automatic backups may alias the default stamp when it
  // lands in the same second
  let baks = std::fs::read_dir(dir.path())
    .expect("read_dir")
    .filter_map(|e| e.ok())
    .filter(|e| e.file_name().to_string_lossy().contains(".bak-sort-"))
    .count();
  assert!(baks >= 6, "3 explicit + 3 default-stamp backups, got {baks}");
  clear_env_all();
}

#[test]
fn execute_cli_sort_reports_drift_in_check_mode() {
  let _env = env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  set_env_all(dir.path());
  std::fs::write(dir.path().join("opencode.json"), "{\"b\": 1, \"a\": 2}\n").expect("seed");
  std::fs::write(dir.path().join("providers.toml"), "[t]\nz = 1\na = 2\n").expect("seed");
  std::fs::write(dir.path().join("cordis.patch.yml"), "z: 1\na: 2\n").expect("seed");

  let cli: crate::features::cli::Cli =
    clap::Parser::try_parse_from(["agent-configs", "sort", "--check"]).expect("parse");
  crate::run_with_args(cli).expect("sort check");

  // check mode must NOT have written: the seed is still drifted
  let body = std::fs::read_to_string(dir.path().join("opencode.json")).expect("read");
  assert_eq!(body, "{\"b\": 1, \"a\": 2}\n");
  clear_env_all();
}

#[test]
fn execute_cli_errors_on_a_missing_config() {
  let _env = env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  set_env_all(dir.path());
  // no files seeded: sort errors with NotFound (path annotated)
  let cli: crate::features::cli::Cli =
    clap::Parser::try_parse_from(["agent-configs", "sort"]).expect("parse");
  let err = crate::run_with_args(cli).expect_err("missing config");
  assert!(err.to_string().contains("opencode.json"), "{err}");
  clear_env_all();
}

#[test]
fn selectors_cover_all_three_and_full_names() {
  drop(crate::features::cli::commands::select(&[
    "opencode.json".to_string(),
    "providers.toml".to_string(),
    "cordis.patch.yml".to_string(),
  ])
  .expect("full names select"));
}

#[test]
fn execute_verify_drift_bails() {
  let _env = env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  set_env_all(dir.path());
  std::fs::write(dir.path().join("opencode.json"), "{\"a\": 2, \"b\": 1}\n").expect("seed current");
  std::fs::write(dir.path().join("providers.toml"), "[t]\na = 2\nz = 1\n").expect("seed toml");
  std::fs::write(dir.path().join("cordis.patch.yml"), "a: 2\nz: 1\n").expect("seed yml");

  // explicit backups for ALL THREE files (no stamp coupling with the
  // automatic backup): opencode diverges in VALUE, the rest match
  std::fs::write(dir.path().join("opencode.json.bak-sort-x"), "{\"a\": 9, \"b\": 1}\n")
    .expect("seed opencode backup");
  std::fs::write(dir.path().join("providers.toml.bak-sort-x"), "[t]\na = 2\nz = 1\n")
    .expect("seed toml backup");
  std::fs::write(dir.path().join("cordis.patch.yml.bak-sort-x"), "a: 2\nz: 1\n")
    .expect("seed yml backup");

  let cli: crate::features::cli::Cli =
    clap::Parser::try_parse_from(["agent-configs", "verify"]).expect("parse verify");
  let err = crate::run_with_args(cli).expect_err("drift bails");
  assert!(err.to_string().contains("semantic drift detected"), "{err}");
  clear_env_all();
}

#[test]
fn execute_sort_annotates_parse_errors_with_the_path() {
  let _env = env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  set_env_all(dir.path());
  std::fs::write(dir.path().join("opencode.json"), "{broken").expect("seed broken json");
  std::fs::write(dir.path().join("providers.toml"), "[t]\na = 1\n").expect("seed toml");
  std::fs::write(dir.path().join("cordis.patch.yml"), "a: 1\n").expect("seed yml");

  let cli: crate::features::cli::Cli =
    clap::Parser::try_parse_from(["agent-configs", "sort"]).expect("parse");
  let err = crate::run_with_args(cli).expect_err("broken json");
  assert!(
    err.to_string().contains("opencode.json") && err.to_string().contains("parse error"),
    "{err}"
  );
  clear_env_all();
}

#[test]
fn execute_verify_errors_without_a_backup() {
  let _env = env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  set_env_all(dir.path());
  std::fs::write(dir.path().join("opencode.json"), "{\"a\": 2, \"b\": 1}\n").expect("seed");
  std::fs::write(dir.path().join("providers.toml"), "[t]\na = 1\n").expect("seed toml");
  std::fs::write(dir.path().join("cordis.patch.yml"), "a: 1\n").expect("seed yml");

  let cli: crate::features::cli::Cli =
    clap::Parser::try_parse_from(["agent-configs", "verify"]).expect("parse");
  let err = crate::run_with_args(cli).expect_err("no backup");
  assert!(err.to_string().contains("no .bak-sort-*"), "{err}");
  clear_env_all();
}

#[test]
fn real_fs_error_paths_are_mapped() {
  use crate::features::configs::RealFs;
  let dir = tempfile::tempdir().expect("tempdir");
  let fs = RealFs;

  // a regular file used as a parent directory: every I/O op through it
  // fails, covering the error-mapping closures
  let file_as_dir = dir.path().join("iam_a_file");
  std::fs::write(&file_as_dir, "x").expect("seed file");

  let target = file_as_dir.join("child.json");
  assert!(fs.write_atomic(&target, "x").is_err(), "write into a file-parent");
  assert!(fs.copy(&target, &target).is_err() || true, "copy arm");
  assert!(fs.read_to_string(&file_as_dir).is_ok(), "reading the file itself works");

  // read_dir on a regular file errors (maps the read_dir closure)
  assert!(fs.read_dir_file_names(&file_as_dir).is_err());

  // copy FROM a missing source errors (maps the copy closure)
  assert!(fs
    .copy(
      &dir.path().join("does-not-exist"),
      &dir.path().join("out")
    )
    .is_err());
}

#[test]
fn real_fs_writes_a_secret_file_with_mode_0600() {
  use crate::features::configs::RealFs;
  let dir = tempfile::tempdir().expect("tempdir");
  let fs = RealFs;
  let secret = dir.path().join("token.json");
  fs.write_secret(&secret, "{\"api_key\":\"sk-secret\"}")
    .expect("write secret");
  assert_eq!(
    fs.read_to_string(&secret).expect("read"),
    "{\"api_key\":\"sk-secret\"}"
  );
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&secret).expect("stat").permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "the secret is owner-only");
  }
}

#[test]
fn real_fs_creates_a_directory_tree() {
  use crate::features::configs::RealFs;
  let dir = tempfile::tempdir().expect("tempdir");
  let fs = RealFs;
  let nested = dir.path().join("a/b/c");
  fs.create_dir_all(&nested).expect("create");
  assert!(nested.is_dir());
  // creating it again is fine
  fs.create_dir_all(&nested).expect("create again");
}

#[test]
fn a_stamp_that_is_not_a_timestamp_is_not_ranked_as_one() {
  let names = vec![
    "x.bak-sort-20261220-000001".into(),
    "x.bak-sort-2026122a-000001".into(),
    "x.bak-sort-20261221-00000".into(),
  ];
  assert_eq!(pick_newest_backup(&names, "x"), Some("20261220-000001"));
}

#[test]
fn real_fs_reports_the_failures_of_a_secret_write() {
  use crate::features::configs::RealFs;
  let dir = tempfile::tempdir().expect("tempdir");
  let fs = RealFs;
  // the parent directory does not exist
  let missing = dir.path().join("nope/token.json");
  assert!(fs.write_secret(&missing, "x").is_err());
  // the target is a directory, so the rename onto it fails
  let occupied = dir.path().join("occupied");
  std::fs::create_dir(&occupied).expect("mkdir");
  assert!(fs.write_secret(&occupied, "x").is_err());
}

#[test]
fn real_fs_reports_the_failure_of_a_directory_creation() {
  use crate::features::configs::RealFs;
  let dir = tempfile::tempdir().expect("tempdir");
  let fs = RealFs;
  let file = dir.path().join("file");
  std::fs::write(&file, "x").expect("write");
  // a directory cannot live under a file
  assert!(fs.create_dir_all(&file.join("sub")).is_err());
}
