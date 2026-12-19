{
  inputs = {
    # Policy, as in /etc/nixos: `nixpkgs` IS unstable.
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

    # The systems to expose outputs for. flake/functions/for-each-system.nix
    # filters this list down to the systems the parts actually build on.
    systems.url = "github:nix-systems/default";
  };

  outputs =
    inputs@{ nixpkgs, systems, ... }:
    let
      for-each-system = import ./flake/functions/for-each-system.nix {
        inherit nixpkgs systems;
      };

      # The overlay IS the namespace: every leaf directory under overlays/pkgs
      # becomes a nested attribute path in the package set (see
      # overlays/default.nix).
      overlay = import ./overlays { inherit inputs; };

      pkgs-for-system =
        system:
        import nixpkgs {
          inherit system;
          overlays = [ overlay ];
        };
    in
    {
      # Consumption from another flake, via the overlay:
      #   overlays = [ inputs.nix-parts.overlays.default ];
      # after which the package is, in the repo's namespace,
      # pkgs.nix-parts.development.ai.agents.de.deepseek-harness. Its sibling
      # dependency (nodejs-official) rides along in the same namespace at
      # nix-parts.development.we.no.nodejs-official.
      overlays.default = overlay;

      # Optional NixOS parts. `default` imports the whole tree -- every
      # module is opt-in through its own enable option -- and the named
      # attributes are the individual modules, for precise imports:
      #   inputs.nix-parts.nixosModules.ssh-agent-switcher
      nixosModules = {
        default = import ./modules/nixos;
        ssh-agent-switcher = import ./modules/nixos/programs/ssh-agent-switcher;
      };

      # The namespace itself, for direct consumption (mirrors /etc/nixos,
      # which exposes its package set the same way and has no `packages`
      # output at all -- `nix flake check` requires packages.<system> to be
      # flat, so the namespaced tree can only live here):
      #   nix build .#nix-parts.development.ai.agents.de.deepseek-harness
      legacyPackages = for-each-system pkgs-for-system;

      devShells = for-each-system (
        system:
        import ./flake/dev_shell.nix {
          pkgs = pkgs-for-system system;
          inherit inputs;
        }
      );

      formatter = for-each-system (system: (pkgs-for-system system).nixfmt);
    };
}
