# The dev shell: the Nix tooling for the format and check workflow, this
# repo's own parts, and the interactive fish entry (nexus-trade style).
{ pkgs }:
let
  # The base tooling. fish is appended separately below, so this list
  # stays about tooling, not about the login shell.
  pkgs-base = with pkgs; [
    nix
    git
    nil
    nixd
    nixfmt

    # The linters of the format and check workflow: statix for Nix
    # anti-patterns, deadnix for unused declarations, and nix-lint as
    # the one entry point that runs the whole set (check by default,
    # `nix-lint fix` to apply).
    statix
    deadnix
    pkgs."nix-parts".development.nix.nix-lint

    # This repo's own parts, the way /etc/nixos's shell carries its own.
    # The root attr is hyphenated, so expression access quotes it
    # (pkgs.nix-parts... would parse as subtraction).
    pkgs."nix-parts".development.ai.agents.de.deepseek-harness
  ];
in
{
  default = pkgs.mkShell {
    packages = pkgs-base ++ (with pkgs; [ fish ]);

    shellHook = ''
      export SHELL=$(command -v fish)

      # Only exec fish for a real interactive `nix develop`. During
      # profile re-realization (e.g. direnv `use flake` rebuilding the
      # devshell) the shellHook also runs with a TTY inside the
      # derivation build shell; exec'ing fish there re-enters direnv ->
      # `use flake` -> nix develop ... infinite recursion until the
      # stacked environments exceed ARG_MAX. IN_NIX_SHELL is set by nix
      # develop / nix-shell for their shells but NOT inside a
      # derivation build -- that is the discriminator (checked together
      # with the TTY test, so `nix develop -c <cmd>` stays non-fish).
      if [ -t 0 ] && [ -n "''${IN_NIX_SHELL:-}" ]; then
        exec fish
      fi
    '';
  };
}
