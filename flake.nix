{
  inputs = {
    # Policy, as in /etc/nixos: `nixpkgs` IS unstable.
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

    # The systems to expose outputs for. flake/functions/for-each-system.nix
    # filters this list down to the systems the parts actually build on.
    systems.url = "github:nix-systems/default";

    # maki's MSRV (rustc 1.99) exceeds nixpkgs' rustc: the package builds
    # against a rust-overlay toolchain, so the package sets carry the
    # overlay underneath the parts overlay (see pkgs-overlays below).
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    inputs@{ nixpkgs, systems, ... }:
    let
      for-each-system = import ./flake/functions/for-each-system.nix {
        inherit nixpkgs systems;
      };

      inherit
        (import ./flake/functions/get-overlays.nix {
          inherit inputs numCpuCores;
        })
        overlays
        overlays-merged
        ;

      pkgs-for-system = import ./flake/functions/pkgs-for-system.nix {
        inherit nixpkgs;
        # rust-overlay underneath the parts overlay: `rust-bin` resolves
        # in the final set, where maki's platform is built.
        overlays = [
          inputs.rust-overlay.overlays.default
        ]
        ++ overlays;
      };

      # The machine's real core count, read at eval time through a tiny
      # local derivation (ai-agent-base's logic). Computed against a
      # base, overlay-free set so an `nproc` does not force the chain.
      numCpuCores = import ./flake/evaluations/for-each-system/num-cpu-cores.nix {
        for-each-system = import ./flake/functions/for-each-system.nix {
          inherit nixpkgs systems;
        };
        pkgs-for-system = system: import nixpkgs { inherit system; };
        inherit nixpkgs;
      };

      inherit (import ./flake/functions/nixos-modules-outputs.nix { })
        nixosModules
        ;
    in
    {
      # Consumption from another flake, via the overlay:
      #   overlays = [ inputs.nix-parts.overlays.default ];
      # after which the parts are, in the repo's namespace,
      # pkgs.nix_parts.development.ai.agents.de.deepseek-harness and so on.
      overlays = overlays-merged;

      # Optional NixOS parts; see flake/functions/nixos-modules-outputs.nix.
      #   inputs.nix-parts.nixosModules.ssh-agent-switcher
      inherit nixosModules;

      # The namespace tree, for direct consumption (mirrors /etc/nixos,
      # which exposes its package set the same way and has no `packages`
      # output at all -- `nix flake check` requires packages.<system> to be
      # flat, so the namespaced tree can only live here):
      #   nix build .#nix_parts.development.ai.agents.de.deepseek-harness
      legacyPackages = for-each-system pkgs-for-system;

      # The flat runnable packages (legacyPackages cannot serve `nix run`,
      # which needs this flat `packages` output):
      #   nix run .#agent-configs -- paths
      packages = for-each-system (
        system:
        let
          pkgs = pkgs-for-system system;
          agent-configs = pkgs.nix_parts.development.ai.agents.agent-configs;
        in
        {
          default = agent-configs;
          inherit agent-configs;
        }
      );

      devShells = for-each-system (
        system:
        let
          pkgs = pkgs-for-system system;
        in
        {
          default = import ./flake/dev_shell.nix {
            pkgs = pkgs-for-system system;
          };

          # The agent-configs crate's own toolchain shell, with the LLVM
          # tools for coverage (cargo-llvm-cov reads LLVM_COV/LLVM_PROFDATA;
          # the tools come from nixpkgs' rustc so the profile format matches
          # the compiler by construction — the crate_verify pattern).
          agent-configs =
            let
              rust-llvm-tools = pkgs.rustc.llvmPackages.llvm;
            in
            pkgs.mkShell {
              packages = with pkgs; [
                (rust-bin.stable.latest.minimal)
                rust-analyzer
                cargo-watch
                cargo-edit
                cargo-llvm-cov
                pkgs.nix_parts.development.ai.agents.agent-configs
              ];
              RUST_SRC_PATH = "${pkgs.rust-bin.stable.latest.rust-src}/lib/rustlib/src/rust/library";
              LLVM_COV = "${rust-llvm-tools}/bin/llvm-cov";
              LLVM_PROFDATA = "${rust-llvm-tools}/bin/llvm-profdata";
            };
        }
      );

      formatter = for-each-system (system: (pkgs-for-system system).nixfmt);
    };
}
