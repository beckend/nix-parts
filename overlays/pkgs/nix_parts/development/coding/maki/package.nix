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
  openssl,
  curl,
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
    rev = "5c7e4212bdb30e9279b869e5348a59588ff7a88c";
    hash = "sha256-zB46NaUrOYAp01O2HD4kDOcoTur+Um47Qo6zoERr2xM=";
  };
in

maki-rust-platform.buildRustPackage {
  pname = "maki";
  version = "1.0.21-fork";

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
    perl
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
  #   found
  #
  # Opting out restores the previous behaviour: every vendored -sys crate
  # builds its own bundled C library. aws-lc-sys needs perl for that, which is
  # already in nativeBuildInputs.
  dontCargoUseSystemLibs = 1;

  buildInputs = [
    openssl
    curl
  ];

  # isahc explicitly enables static-curl and static-ssl, so openssl-sys
  # builds OpenSSL from source. We still set OPENSSL_DIR / PKG_CONFIG_PATH
  # so the rest of the tree (and the dynamic-link path, if any other crate
  # needs it) finds the Nix-provided headers.
  OPENSSL_DIR = "${openssl.dev}";
  OPENSSL_LIB_DIR = "${openssl.out}/lib";
  OPENSSL_INCLUDE_DIR = "${openssl.dev}/include";
  PKG_CONFIG_PATH = "${openssl.dev}/lib/pkgconfig:${curl.dev}/lib/pkgconfig";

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
