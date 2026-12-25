{
  buildGoModule,
  buildkit,
  cni-plugins,
  containerd,
  coreutils,
  crun,
  extraPackages ? [ ],
  fetchFromGitHub,
  gnugrep,
  gnused,
  gnutar,
  installShellFiles,
  iproute2,
  iptables,
  lib,
  makeWrapper,
  passt,
  rootlesskit,
  runc,
  slirp4netns,
  stdenv,
  systemd,
  unixtools,
  util-linux,
  zstd,
}:

buildGoModule rec {
  pname = "nerdctl";
  version = "2.4.5";

  src = fetchFromGitHub {
    owner = "containerd";
    repo = "nerdctl";
    rev = "v${version}";
    hash = "sha256-xgwXl4hzJ6eqafGKB7ecfxLBjT6SLIoraSuyHKMCShs=";
  };

  vendorHash = "sha256-ORGWw2fe07v/6Znew8g1b32Bojzq/PZddxkjkA9eCU8=";

  subPackages = [ "cmd/nerdctl" ];

  nativeBuildInputs = [
    makeWrapper
    installShellFiles
  ];

  ldflags =
    let
      t = "github.com/containerd/nerdctl/v2/pkg/version";
    in
    [
      "-s"
      "-w"
      "-X ${t}.Version=v${version}"
      "-X ${t}.Revision=v${version}"
    ];

  # Many checks require a containerd socket and running nerdctl after it's built
  doCheck = false;

  postInstall =
    let
      # Common package sets for PATH construction
      basePkgs = [
        coreutils
        gnugrep
        gnused
        iproute2
        iptables
        rootlesskit
        slirp4netns
        systemd
        util-linux
      ];

      containerRuntimePkgs = [
        runc
        crun
      ];

      buildkitdRuntimePkgs =
        basePkgs
        ++ containerRuntimePkgs
        ++ [
          cni-plugins
          buildkit
        ];

      # PATH for buildkitd wrapper (includes all runtime deps)
      buildkitdPath = lib.makeBinPath buildkitdRuntimePkgs;

      # CNI plugins path
      cniPath = lib.makeBinPath [ cni-plugins ];

      # PATH for containerd-rootless-setuptool.sh
      # rootlesskit: the setuptool invokes it directly (its "check"
      # subcommand and the overlayfs probe) -- it is NOT in the inherited
      # PATH of a bare user session, so the packaged script must carry it.
      # passt: pasta/pesto (and rootlessctl from the rootlesskit bin for
      # pesto introspection) must resolve for pasta-mode installs.
      setupToolPath = lib.makeBinPath (
        basePkgs
        ++ [
          buildkit
          passt
          runc
          crun
          rootlesskit
          "/run/wrappers"
          unixtools.getopt
        ]
      );

      # PATH for containerd-rootless.sh
      # passt is here because rootlesskit resolves its pasta/pesto helpers
      # via LookPath in the parent process (this script's PATH); without it
      # --net=pasta fails with "pasta-binary: not found".
      containerdPath = lib.makeBinPath [
        "/run/wrappers"
        containerd
        coreutils
        cni-plugins
        crun
        runc
        gnugrep
        iproute2
        iptables
        passt
        rootlesskit
        slirp4netns
        unixtools.getopt
        util-linux
      ];

      # PATH for nerdctl CLI
      # Includes gnutar, coreutils, and zstd so that `nerdctl cp` can find
      # `tar`, `cp`, and zstd decompression at runtime.
      nerdctlPath = lib.makeBinPath (
        [
          buildkit
          coreutils
          crun
          gnutar
          iptables
          rootlesskit
          runc
          slirp4netns
          util-linux
          zstd
        ]
        ++ extraPackages
      );

    in
    ''
      cp -r $src/extras/rootless/*.sh $out/bin

      # Fix hardcoded /bin/echo paths in shell scripts
      for file in $out/bin/*.sh; do
        if [ -f "$file" ]; then
          sed -i 's|/bin/echo|${coreutils}/bin/echo|g' "$file"
        fi
      done

      # Patch setuptool to use the OCI worker and drop --containerd-worker-net=bridge
      # (which expects /opt/cni/bin/bridge, absent on NixOS). Also strip the
      # now-empty `if buildkitd --help | grep -q bridge; then ... fi` block.
      substituteInPlace $out/bin/containerd-rootless-setuptool.sh \
        --replace-quiet 'command -v "buildkitd"' 'command -v "${placeholder "out"}/bin/buildkitd-wrapped"' \
        --replace-quiet 'nsenter -- buildkitd' 'nsenter -- ${placeholder "out"}/bin/buildkitd-wrapped' \
        --replace-quiet '--oci-worker=true --oci-worker-rootless=true --containerd-worker=false' '--oci-worker=true --containerd-worker=false' \
        --replace-quiet '--oci-worker=false --containerd-worker=true --containerd-worker-rootless=true' '--oci-worker=true --containerd-worker=false'
      sed -i -e '/containerd-worker-net=bridge/d' $out/bin/containerd-rootless-setuptool.sh
      sed -i -e '/if buildkitd --help | grep -q bridge/,/^[[:space:]]*fi$/d' $out/bin/containerd-rootless-setuptool.sh

      # Patch containerd-rootless.sh to use true rootless mode. Removing the
      # line that carries --disable-host-loopback + --port-driver=builtin
      # switches rootlesskit out of setuid mode into a real user namespace,
      # which is required for buildkitd's EUID==0 check to pass.
      sed -i -e '/--disable-host-loopback/d' $out/bin/containerd-rootless.sh

      # Optional child-side hook: sourced right before containerd is exec'd
      # inside the rootlesskit child mount namespace. Consumers that need
      # extra bind mounts the upstream script does not know about (the
      # fleet's nix-snapshotter integration binds its /run and data dirs)
      # point CONTAINERD_ROOTLESS_CHILD_HOOK at a shell snippet.
      sed -i -e 's|exec containerd "\$@"$|if [ -n "''${CONTAINERD_ROOTLESS_CHILD_HOOK:-}" ]; then . "''${CONTAINERD_ROOTLESS_CHILD_HOOK}"; fi; exec containerd "$@"|' $out/bin/containerd-rootless.sh

      # Default CONTAINERD_ROOTLESS_ROOTLESSKIT_FLAGS in the setuptool-generated
      # systemd unit to pasta networking: --net=pasta --port-driver=pesto.
      # pesto (passt's port daemon) serves the same rootlesskit PortManager API
      # nerdctl's OCI hook drives for -p (pkg/rootlessutil/port_linux.go), which
      # the "implicit" driver does NOT (it auto-forwards every bound port and
      # breaks nerdctl run -p). Without a port driver, nerdctl's OCI hook panics
      # (nil deref in getPortMapOpts) when -p is used. The default is only
      # applied when the user has not set the env var explicitly; existing
      # installed units keep whatever they were installed with. Opt back out
      # with CONTAINERD_ROOTLESS_ROOTLESSKIT_FLAGS="--port-driver=slirp4netns"
      # at setuptool-install time (slirp4netns stays on PATH).
      # The value is quoted: a multi-token assignment without quotes makes
      # systemd split the line at the space and DROP the second token
      # ("Invalid environment assignment, ignoring: --port-driver=pesto").
      # The ''$ escapes produce literal $ characters in the output string so
      # bash parameter expansion works correctly at setuptool runtime.
      sed -i -e 's|Environment=CONTAINERD_ROOTLESS_ROOTLESSKIT_FLAGS=''${CONTAINERD_ROOTLESS_ROOTLESSKIT_FLAGS:-}|Environment=CONTAINERD_ROOTLESS_ROOTLESSKIT_FLAGS="''${CONTAINERD_ROOTLESS_ROOTLESSKIT_FLAGS:---net=pasta --port-driver=pesto}"|' $out/bin/containerd-rootless-setuptool.sh

      # Create wrapped buildkitd binary with proper environment
      # This ensures CNI_PATH and all runtime deps are available for rootless mode
      cat > $out/bin/buildkitd-wrapped << 'WRAPPER_EOF'
      #!/bin/sh
      export PATH='${buildkitdPath}'
      export CNI_PATH='${cniPath}'
      exec ${buildkit}/bin/buildkitd \
        --oci-cni-binary-dir=${cniPath} \
        --oci-cni-config-path="$HOME/.config/cni/net.d/nerdctl-bridge.conflist" \
        --oci-worker-binary=${runc}/bin/runc \
        "$@"
      WRAPPER_EOF
      chmod +x $out/bin/buildkitd-wrapped

      # Wrap containerd-rootless-setuptool.sh
      wrapProgram $out/bin/containerd-rootless-setuptool.sh \
        --set PATH "$out/bin:${setupToolPath}"

      # Wrap containerd-rootless.sh
      wrapProgram $out/bin/containerd-rootless.sh \
        --set PATH "${containerdPath}"

      # Wrap the nerdctl binary with PATH and CNI_PATH
      wrapProgram $out/bin/nerdctl \
        --set PATH "${nerdctlPath}" \
        --set CNI_PATH "${cniPath}"

      # Now create a wrapper that defaults to crun runtime
      # Move the wrapped binary to a different name
      mv $out/bin/nerdctl $out/bin/.nerdctl-wrapped-env

      # Create the crun-default wrapper
      cat > $out/bin/nerdctl << NERDCTL_EOF
      #!/bin/sh
      # Default to crun runtime to match containerd configuration
      # Only add --runtime if not already specified and command is 'run'
      if [ "\$1" = "run" ]; then
        # Check if --runtime is already in the arguments
        has_runtime=false
        for arg in "\$@"; do
          case "\$arg" in
            --runtime*) has_runtime=true; break ;;
          esac
        done
        
        if [ "\$has_runtime" = false ]; then
          shift
          exec ${placeholder "out"}/bin/.nerdctl-wrapped-env run --runtime crun "\$@"
        fi
      fi

      exec ${placeholder "out"}/bin/.nerdctl-wrapped-env "\$@"
      NERDCTL_EOF
      chmod +x $out/bin/nerdctl
    ''
    + lib.optionalString (stdenv.buildPlatform.canExecute stdenv.hostPlatform) ''
      # Set HOME to a writable directory for completion generation
      # homeless-shelter error workaround.
      export HOME=$(mktemp -d)

      installShellCompletion --cmd nerdctl \
        --bash <($out/bin/nerdctl completion bash) \
        --fish <($out/bin/nerdctl completion fish) \
        --zsh <($out/bin/nerdctl completion zsh)

      rm -rf "$HOME"
    '';

  doInstallCheck = false;

  meta = {
    homepage = "https://github.com/containerd/nerdctl";
    changelog = "https://github.com/containerd/nerdctl/releases/tag/v${version}";
    description = "Docker-compatible CLI for containerd";
    mainProgram = "nerdctl";
    license = lib.licenses.asl20;
    maintainers = [ ];
    platforms = lib.platforms.linux;
  };
}
