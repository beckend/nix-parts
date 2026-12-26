# maki — AI coding agent (native Rust TUI), copied from /etc/nixos'
# standalone ai-agent-base overlay (this/development/coding/maki).
#
# Difference to the original: the rust platform is built HERE instead of
# taking the consumer-side `this-rust-platform` helper -- the package
# carries its own toolchain requirement (maki's MSRV, rustc 1.99, exceeds
# nixpkgs' rustc) and only needs the consuming set to apply rust-overlay
# so `rust-bin` resolves.
{
  lib,
  fetchFromGitHub,
  makeRustPlatform,
  rust-bin,
  pkg-config,
  perl,
  cmake,
  python3,
  cargo-nextest,
  stdenv,
  nix-update-script,
}:

let
  # The scoped platform over rust-overlay's latest stable minimal
  # toolchain (ai-agent-base's `this-rust-platform`, inlined).
  maki-rust-platform = makeRustPlatform {
    rustc = rust-bin.stable.latest.minimal;
    cargo = rust-bin.stable.latest.minimal;
  };

  makiSrc = fetchFromGitHub {
    owner = "beckend";
    repo = "maki";
    rev = "a4fb3705f72fe843c9883d486325877ca35b14e6";
    hash = "sha256-QNF1YNgcwTJR2DtFvWZb27LfIaT6OFolNXXIdv9sZQ4=";
  };
in

maki-rust-platform.buildRustPackage {
  pname = "maki";
  version = "1.0.30-fork";

  src = makiSrc;

  # The lock file names two git dependencies. With their hashes known, nixpkgs
  # fetches them without their submodules: syntect's test submodule is a
  # multi-gigabyte package index that the build never reads, and fetching it
  # times out on a slow link. The hashes are the ones the fork's own flake
  # pins, so the two builds vendor the same trees.
  cargoLock = {
    lockFile = makiSrc + "/Cargo.lock";
    outputHashes = {
      "crossterm-0.29.0" = "sha256-r2Xsxw8+eqESsJKaax5pb/rIWshkoqi5E81Dkh8snZ8=";
      "syntect-5.3.0" = "sha256-ZszhXL+Bd0zZGOfOodvP4z6dLD3jJr3pO07riwFUC70=";
    };
  };

  nativeBuildInputs = [
    pkg-config
    # aws-lc-sys, the crypto provider rustls uses, generates its assembly
    # with perl.
    perl
    # wasmtime ships the C headers tree-sitter's Wasm support needs, and
    # they are installed with cmake. cmake's setup hook would try to
    # configure maki itself, so the configure step is off.
    cmake
    # pyo3, the Python sandbox's binding, needs an interpreter to build
    # against.
    python3
    # The test suite runs under nextest, which gives every test a process of
    # its own. See the check phase below.
    cargo-nextest
  ];

  dontUseCmakeConfigure = true;

  # The suite needs a process per test: `isolated_home` points the per-user
  # directories at a temp dir, and under `cargo test` one process serves
  # every test in a binary, so an earlier test can fix the base dirs to the
  # real home first. The suite refuses to run that way, so the check runs
  # under nextest, which is how `just test` runs it. The scope matches the
  # default check phase: the root package's own tests.
  checkPhase = ''
    runHook preCheck
    cargo nextest run --release -p maki
    runHook postCheck
  '';

  buildInputs = [
    stdenv.cc.cc.lib
  ];

  # Opt out of nixpkgs' global "use the system library" switches for rust
  # builds. Since 2026-11 the cargo setup hook exports
  # AWS_LC_SYS_USE_SYSTEM=1 (plus OPENSSL_NO_VENDOR=1, ZSTD_SYS_USE_PKG_CONFIG=1,
  # LIBZ_SYS_STATIC=0, ...) for EVERY rust build, unless this variable is set:
  #
  #   if [[ -z "${dontCargoUseSystemLibs-}" ]]; then
  #     preConfigureHooks+=(cargoUseSystemLibs)
  #   fi
  #
  # Those switches only pay off for crates fetched from crates.io: nixpkgs'
  # crate overrides (default-crate-overrides.nix) add the matching system
  # library to buildInputs, but ONLY for crates.io sources. maki's
  # dependencies are VENDORED (cargoLock -> cargo vendor dir), so the
  # overrides never reach them and the vendored build scripts hunt for system
  # libraries that are not in the build environment:
  #
  #   AWS_LC_SYS_USE_SYSTEM=1 requires a system-installed AWS-LC, but none was
  # found
  #
  # Opting out restores the previous behaviour: every vendored -sys crate
  # builds its own bundled C library. aws-lc-sys needs perl for that, which
  # is already in nativeBuildInputs.
  dontCargoUseSystemLibs = 1;

  # Silence harmless warnings; the build is otherwise fine.
  RUSTFLAGS = lib.optionals stdenv.hostPlatform.isDarwin [
    "-C link-arg=-fstack-protector"
  ];

  meta = {
    description = "AI coding agent. Native Rust TUI. Immediate startup, 60 FPS, low memory.";
    homepage = "https://maki.sh";
    repository = "https://github.com/tontinton/maki";
    license = lib.licenses.mit;
    mainProgram = "maki";
    platforms = lib.platforms.unix;
  };

  passthru.updateScript = nix-update-script { };
}
