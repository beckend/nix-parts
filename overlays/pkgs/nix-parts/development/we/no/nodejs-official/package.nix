{
  lib,
  stdenv,
  runCommand,
  fetchurl,
  patchelf,
  gcc-unwrapped,
  libc,
  libgcc,
}:

let
  nodejs-official = stdenv.mkDerivation (finalAttrs: {
    pname = "nodejs-official";
    version = "26.13.1";

    # The nodejs.org binary tarball, not nixpkgs' source build. Tools that
    # introspect the running node binary at runtime fail on the hardened
    # nixpkgs build: dsh's `node-addon-require-builtin` scans the binary for
    # internal field accessors and reports
    # `Unsupported/no-getter (x64 sysv getter is not a recognized this->field
    # accessor)`, on every nodejs version nixpkgs ships (22 and 24 tested).
    #
    # The 26 series is what the harness asks for: dsh 0.2.3-alpha.2 and
    # 0.3.0-alpha.1 both declare `engines.node: ^24.22.3 || >=26.13.1`, and
    # 26.13.1 is the newest 26.x published -- so the pin sits on the first
    # release the harness accepts on the 26 line.
    src = fetchurl {
      url = "https://nodejs.org/dist/v${finalAttrs.version}/node-v${finalAttrs.version}-linux-x64.tar.xz";
      hash = "sha256-XAY+Rrqw+8HBfMRF1/8SnL3NBHG+btg7arhk+BQ7yGQ=";
    };

    nativeBuildInputs = [ patchelf ];

    # The tarball links against the host's libstdc++/libgcc, which NixOS has no
    # loader path for; these give the loader something to resolve them to.
    buildInputs = [
      libc
      libgcc
      gcc-unwrapped.lib
    ];

    dontUnpack = true;
    dontPatchELF = true;
    # The strip hook would remove symbols nothing else here reads, and dsh's
    # addon looks at the binary's symbols at runtime. Keep the tarball's own.
    dontStrip = true;

    installPhase = ''
      runHook preInstall

      mkdir -p $out
      tar -xJf "$src" --strip-components=1 -C $out

      # The rpath is set BEFORE the interpreter, and that order is load-bearing.
      #
      # `autoPatchelfHook` does the opposite -- it runs `patchelf
      # --set-interpreter` first and `--set-rpath` second -- and the binary it
      # produces dies with SIGSEGV inside the dynamic loader's `dl_main`,
      # before it ever reaches `main`. The cause is the first call itself: the
      # tarball's interpreter path (`/lib64/ld-linux-x86-64.so.2`, 27 bytes) is
      # shorter than the nix one, so `--set-interpreter` has to grow PT_INTERP
      # and appends a segment for it; the second call then rewrites an ELF that
      # already carries that extra segment and lands the RUNPATH string outside
      # the range the loader maps. Setting the rpath first (so the file is
      # rewritten once, with the interpreter change last) produces a binary that
      # starts.
      #
      # Only `bin/node` is an ELF file in the tarball -- `npm`, `npx` and
      # `corepack` are scripts and symlinks -- so it is the only one to patch.
      #
      # The rpath holds the tarball's own libstdc++/libgcc; glibc itself is
      # found through the interpreter, which lives next to it.
      patchelf --set-rpath "${gcc-unwrapped.lib}/lib:${libgcc}/lib" $out/bin/node
      patchelf --set-interpreter "${libc}/lib/ld-linux-x86-64.so.2" $out/bin/node

      runHook postInstall
    '';

    # A loader crash is a SIGSEGV before `main`, so nothing downstream of the
    # build would ever notice it: the broken binary installed, and every `dsh`
    # invocation died with exit 139. Assert the binary actually runs here, so
    # a regression fails the build instead of shipping.
    postInstall = ''
      $out/bin/node --version | grep -qx 'v${finalAttrs.version}'
      $out/bin/node -e 'process.exit(0)'
    '';

    passthru.tests.node-version = runCommand "${finalAttrs.pname}-version-test" { } ''
      ${nodejs-official}/bin/node --version | grep -qx 'v${finalAttrs.version}'
      ${nodejs-official}/bin/node -e 'process.exit(0)'
      touch $out
    '';

    meta = {
      description = "Node.js from the official nodejs.org binary tarball";
      homepage = "https://nodejs.org/";
      license = lib.licenses.mit;
      platforms = lib.platforms.linux;
      sourceProvenance = with lib.sourceTypes; [ binaryNativeCode ];
      mainProgram = "node";
    };
  });
in
nodejs-official
