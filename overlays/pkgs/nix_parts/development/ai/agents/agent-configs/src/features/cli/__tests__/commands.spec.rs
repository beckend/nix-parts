//! clap surface tests for the config CLI.

use crate::features::cli::Cli;
use clap::Parser;

#[test]
fn parses_backup_without_stamp() {
  let cli = Cli::try_parse_from(["agent-configs", "backup"]).expect("parse backup");
  let Cli { command } = cli;
  assert!(matches!(command, crate::features::cli::commands::Command::Backup { stamp: None }));
}

#[test]
fn parses_backup_with_stamp() {
  let cli =
    Cli::try_parse_from(["agent-configs", "backup", "--stamp", "20261222-000000"]).expect("parse");
  let Cli { command } = cli;
  assert!(
    matches!(
      &command,
      crate::features::cli::commands::Command::Backup { stamp }
        if stamp.as_deref() == Some("20261222-000000")
    ),
    "backup with stamp"
  );
}

#[test]
fn parses_sort_with_check_and_only() {
  let cli = Cli::try_parse_from(["agent-configs", "sort", "--check", "--only", "maki"])
    .expect("parse sort");
  let Cli { command } = cli;
  assert!(
    matches!(
      &command,
      crate::features::cli::commands::Command::Sort { check, only }
        if *check && only.len() == 1 && only[0] == "maki"
    ),
    "sort with check and only"
  );
}

#[test]
fn parses_verify_with_against() {
  let cli = Cli::try_parse_from(["agent-configs", "verify", "--against", "/tmp/x"]).expect("parse");
  let Cli { command } = cli;
  assert!(
    matches!(
      &command,
      crate::features::cli::commands::Command::Verify { against, only }
        if against.as_deref() == Some(std::path::Path::new("/tmp/x")) && only.is_empty()
    ),
    "verify with against"
  );
}

#[test]
fn parses_paths() {
  assert!(Cli::try_parse_from(["agent-configs", "paths"]).is_ok());
}

#[test]
fn selectors_reject_unknown_and_accept_known() {
  use crate::features::cli::commands::select;
  assert!(select(&["bogus".to_string()]).is_err(), "unknown selector");
  assert!(select(&["maki".to_string()]).is_ok());
  assert!(select(&["dsh".to_string()]).is_ok());
  assert!(select(&["opencode".to_string()]).is_ok());
}

#[test]
fn parses_the_migrate_targets() {
  let cli = Cli::try_parse_from(["agent-configs", "migrate", "maki"]).expect("parse migrate maki");
  let Cli { command } = cli;
  assert!(matches!(
    command,
    crate::features::cli::commands::Command::Migrate {
      target: Some(crate::features::cli::commands::MigrateTarget::Maki { .. }),
      source: None,
      auth: None,
      no_sort: false
    }
  ));

  let cli = Cli::try_parse_from(["agent-configs", "migrate", "dsh"]).expect("parse migrate dsh");
  let Cli { command } = cli;
  assert!(matches!(
    command,
    crate::features::cli::commands::Command::Migrate {
      target: Some(crate::features::cli::commands::MigrateTarget::Dsh { .. }),
      source: None,
      auth: None,
      no_sort: false
    }
  ));
}

#[test]
fn the_migrate_defaults_point_at_the_home() {
  use crate::features::cli::commands::{
    default_dsh_home, default_dsh_install_dir, default_maki_auth_dir, default_maki_providers,
    default_opencode_auth, default_opencode_source,
  };
  let _env = crate::features::configs::env_lock();
  // the XDG variables and DSH_HOME are out of the way, so the defaults fall
  // back to the home directory
  let saved: Vec<(String, Option<std::ffi::OsString>)> = [
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
    "DSH_HOME",
  ]
  .iter()
  .map(|name| {
    let value = std::env::var_os(name);
    unsafe { std::env::remove_var(name) };
    ((*name).to_string(), value)
  })
  .collect();
  let source = default_opencode_source().expect("source");
  assert!(
    source.ends_with(".config/opencode/opencode.json"),
    "{}",
    source.display()
  );
  let providers = default_maki_providers().expect("providers");
  assert!(
    providers.ends_with(".config/maki/providers.toml"),
    "{}",
    providers.display()
  );
  let auth = default_opencode_auth();
  assert!(
    auth.ends_with(".local/share/opencode/auth.json"),
    "{}",
    auth.display()
  );
  let auth_dir = default_maki_auth_dir();
  assert!(auth_dir.ends_with("maki/auth"), "{}", auth_dir.display());
  let dsh_home = default_dsh_home().expect("dsh home");
  assert!(dsh_home.ends_with(".dsh"), "{}", dsh_home.display());
  let install = default_dsh_install_dir();
  assert!(
    install.ends_with("dsh/bun/install"),
    "{}",
    install.display()
  );

  // an empty DSH_HOME is no home
  unsafe { std::env::set_var("DSH_HOME", "") };
  let dsh_home = default_dsh_home().expect("dsh home");
  assert!(dsh_home.ends_with(".dsh"), "{}", dsh_home.display());

  for (name, value) in saved {
    unsafe {
      match value {
        | Some(value) => std::env::set_var(&name, value),
        | None => std::env::remove_var(&name),
      }
    }
  }
}

#[test]
fn the_migrate_command_resolves_its_default_paths_under_the_home() {
  let _env = crate::features::configs::env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  let home = dir.path();
  // the source of truth the migration reads
  let source_dir = home.join(".config/opencode");
  std::fs::create_dir_all(&source_dir).expect("mkdir");
  std::fs::write(
    source_dir.join("opencode.json"),
    "{\"provider\":{\"acme\":{\"api\":\"https://api.acme.test/v1\",\"models\":{\"m\":{}}}}}\n",
  )
  .expect("seed");

  // the overrides the migration's defaults honour
  unsafe {
    std::env::set_var("AGENT_CONFIGS_OPENCODE_JSON", source_dir.join("opencode.json"));
    std::env::set_var("AGENT_CONFIGS_MAKI_PROVIDERS", home.join(".config/maki/providers.toml"));
    std::env::set_var("AGENT_CONFIGS_MAKI_AUTH_DIR", home.join(".local/state/maki/auth"));
    std::env::set_var("AGENT_CONFIGS_OPENCODE_AUTH", home.join("auth.json"));
  }
  let cli = Cli::try_parse_from(["agent-configs", "migrate", "maki"]).expect("parse");
  let result = crate::run_with_args(cli);
  // the overrides are cleaned up BEFORE the assertions: they are
  // process-global and every resolve() reads them
  unsafe {
    std::env::remove_var("AGENT_CONFIGS_OPENCODE_JSON");
    std::env::remove_var("AGENT_CONFIGS_MAKI_PROVIDERS");
    std::env::remove_var("AGENT_CONFIGS_MAKI_AUTH_DIR");
    std::env::remove_var("AGENT_CONFIGS_OPENCODE_AUTH");
  }

  result.expect("migrate maki");
  let written = home.join(".config/maki/providers.toml");
  assert!(written.is_file(), "{}", written.display());
  let body = std::fs::read_to_string(&written).expect("read");
  assert!(body.contains("[acme]"), "{body}");
}

#[test]
fn the_migrate_command_takes_explicit_paths() {
  let _env = crate::features::configs::env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  let home = dir.path();
  let source = home.join("opencode.json");
  std::fs::write(
    &source,
    "{\"provider\":{\"acme\":{\"api\":\"https://api.acme.test/v1\",\"models\":{\"m\":{}}}}}\n",
  )
  .expect("seed");
  let auth = home.join("auth.json");
  std::fs::write(
    &auth,
    "{\"github-copilot\":{\"type\":\"oauth\",\"access\":\"gho_test\",\"refresh\":\"gho_test\"}}\n",
  )
  .expect("seed");
  // a destination that is already there, so it is backed up
  let destination = home.join("providers.toml");
  std::fs::write(&destination, "[old]\n").expect("seed");
  let auth_dir = home.join("auth");

  let cli = Cli::try_parse_from([
    "agent-configs",
    "migrate",
    "--source",
    source.to_str().expect("path"),
    "--auth",
    auth.to_str().expect("path"),
    "maki",
    "--destination",
    destination.to_str().expect("path"),
    "--auth-dir",
    auth_dir.to_str().expect("path"),
  ])
  .expect("parse");
  crate::run_with_args(cli).expect("migrate maki");

  let body = std::fs::read_to_string(&destination).expect("read");
  assert!(body.contains("[acme]"), "{body}");
  // the old document was backed up
  let backups: Vec<String> = std::fs::read_dir(home)
    .expect("read_dir")
    .filter_map(|entry| entry.ok())
    .map(|entry| entry.file_name().to_string_lossy().to_string())
    .filter(|name| name.starts_with("providers.toml.bak-"))
    .collect();
  assert_eq!(backups.len(), 1, "{backups:?}");
  // the credential was written, locked down
  let credential = auth_dir.join("copilot.json");
  assert!(credential.is_file());
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&credential).expect("stat").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
  }

  // a second run finds the credential current and leaves it alone
  let cli = Cli::try_parse_from([
    "agent-configs",
    "migrate",
    "--source",
    source.to_str().expect("path"),
    "--auth",
    auth.to_str().expect("path"),
    "maki",
    "--destination",
    destination.to_str().expect("path"),
    "--auth-dir",
    auth_dir.to_str().expect("path"),
  ])
  .expect("parse");
  crate::run_with_args(cli).expect("migrate maki again");
}

#[test]
fn the_dsh_migration_command_runs() {
  let _env = crate::features::configs::env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  let home = dir.path();
  let source = home.join("opencode.json");
  std::fs::write(
    &source,
    "{\"provider\":{\"acme\":{\"api\":\"https://api.acme.test/v1\",\"models\":{\"m\":{}}}}}\n",
  )
  .expect("seed");
  let dsh_home = home.join(".dsh");
  std::fs::create_dir_all(&dsh_home).expect("mkdir");
  // both destinations are already there, so they are backed up
  std::fs::write(dsh_home.join("cordis.patch.yml"), "# old\n").expect("seed");
  std::fs::write(dsh_home.join(".credentials.yaml"), "refs: {}\n").expect("seed");

  // the defaults resolve through the overrides
  unsafe {
    std::env::set_var("AGENT_CONFIGS_OPENCODE_JSON", &source);
    std::env::set_var("AGENT_CONFIGS_DSH_HOME", &dsh_home);
    std::env::set_var("AGENT_CONFIGS_DSH_INSTALL_DIR", home.join("install"));
  }
  let cli = Cli::try_parse_from(["agent-configs", "migrate", "dsh"]).expect("parse");
  let result = crate::run_with_args(cli);
  unsafe {
    std::env::remove_var("AGENT_CONFIGS_OPENCODE_JSON");
    std::env::remove_var("AGENT_CONFIGS_DSH_HOME");
    std::env::remove_var("AGENT_CONFIGS_DSH_INSTALL_DIR");
  }
  result.expect("migrate dsh");

  let patch = dsh_home.join("cordis.patch.yml");
  assert!(patch.is_file());
  let credentials = dsh_home.join(".credentials.yaml");
  assert!(credentials.is_file());
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&credentials).expect("stat").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
  }
}

#[test]
fn the_dsh_migration_command_takes_explicit_paths() {
  let _env = crate::features::configs::env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  let home = dir.path();
  let source = home.join("opencode.json");
  std::fs::write(
    &source,
    "{\"provider\":{\"acme\":{\"api\":\"https://api.acme.test/v1\",\"models\":{\"m\":{}}}}}\n",
  )
  .expect("seed");
  // a dsh home with nothing in it: nothing to back up
  let dsh_home = home.join(".dsh");
  std::fs::create_dir_all(&dsh_home).expect("mkdir");

  let cli = Cli::try_parse_from([
    "agent-configs",
    "migrate",
    "--no-sort",
    "--source",
    source.to_str().expect("path"),
    "dsh",
    "--destination",
    dsh_home.join("cordis.patch.yml").to_str().expect("path"),
    "--auth-dir",
    dsh_home.to_str().expect("path"),
    "--install-dir",
    home.join("install").to_str().expect("path"),
  ])
  .expect("parse");
  crate::run_with_args(cli).expect("migrate dsh");

  assert!(dsh_home.join("cordis.patch.yml").is_file());
  assert!(dsh_home.join(".credentials.yaml").is_file());
}

#[test]
fn the_bare_migrate_command_rebuilds_every_consumer() {
  let _env = crate::features::configs::env_lock();
  let dir = tempfile::tempdir().expect("tempdir");
  let home = dir.path();
  // the source of truth and the credential store, in the fake home
  let source = home.join(".config/opencode/opencode.json");
  std::fs::create_dir_all(source.parent().expect("dir")).expect("mkdir");
  std::fs::write(
    &source,
    "{\"provider\":{\"acme\":{\"api\":\"https://api.acme.test/v1\",\"models\":{\"m\":{}}}}}\n",
  )
  .expect("seed");
  let auth = home.join(".local/share/opencode/auth.json");
  std::fs::create_dir_all(auth.parent().expect("dir")).expect("mkdir");
  std::fs::write(
    &auth,
    "{\"github-copilot\":{\"type\":\"oauth\",\"access\":\"gho_test\",\"refresh\":\"gho_test\"}}\n",
  )
  .expect("seed");

  unsafe {
    std::env::set_var("AGENT_CONFIGS_OPENCODE_JSON", &source);
    std::env::set_var(
      "AGENT_CONFIGS_MAKI_PROVIDERS",
      home.join(".config/maki/providers.toml"),
    );
    std::env::set_var("AGENT_CONFIGS_MAKI_AUTH_DIR", home.join(".local/state/maki/auth"));
    std::env::set_var("AGENT_CONFIGS_OPENCODE_AUTH", &auth);
    std::env::set_var("AGENT_CONFIGS_DSH_HOME", home.join(".dsh"));
    std::env::set_var("AGENT_CONFIGS_DSH_INSTALL_DIR", home.join("install"));
  }
  let cli = Cli::try_parse_from(["agent-configs", "migrate"]).expect("parse");
  let result = crate::run_with_args(cli);
  // the overrides are cleaned up BEFORE the assertions
  unsafe {
    for name in [
      "AGENT_CONFIGS_OPENCODE_JSON",
      "AGENT_CONFIGS_MAKI_PROVIDERS",
      "AGENT_CONFIGS_MAKI_AUTH_DIR",
      "AGENT_CONFIGS_OPENCODE_AUTH",
      "AGENT_CONFIGS_DSH_HOME",
      "AGENT_CONFIGS_DSH_INSTALL_DIR",
    ] {
      std::env::remove_var(name);
    }
  }
  result.expect("migrate everything");

  // maki: the provider document and the migrated OAuth credential
  let providers = home.join(".config/maki/providers.toml");
  let providers_body = std::fs::read_to_string(&providers).expect("read");
  assert!(providers_body.contains("[acme]"), "{providers_body}");
  assert!(home.join(".local/state/maki/auth/copilot.json").is_file());
  // dsh: the patch layer and the credentials document (acme carries no api
  // key, so the credentials document holds the copilot grant record only)
  assert!(home.join(".dsh/cordis.patch.yml").is_file());
  let credentials = home.join(".dsh/.credentials.yaml");
  let credentials_body = std::fs::read_to_string(&credentials).expect("read");
  assert!(credentials_body.contains("github-copilot"), "{credentials_body}");
}
