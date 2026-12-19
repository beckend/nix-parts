# This creates for each nested folder, for example:
# pkgs/nix_parts/development/ai/agents/de/deepseek-harness
#   -> nix_parts.development.ai.agents.de.deepseek-harness
#
# The root folder names the namespace in underscore form: parts from this
# repo land in the `nix_parts.*` namespace of whatever package set applies
# the overlay (the way /etc/nixos lands its own parts in `this.*`), and an
# underscore root is a bare identifier in expressions -- no quoting.
#
# A leaf is a directory carrying a package.nix: the scan stops there and the
# package is named after the directory. Everything beside the package.nix
# (patches/, sources, ...) is invisible to the scan and is referenced by the
# package.nix itself.
{
  inputs,
}:
final: _prev:
let
  packages = inputs.nixpkgs.lib.packagesFromDirectoryRecursive {
    inherit (final) callPackage;
    directory = ./pkgs;
  };
in
packages
// {
  # Expose flake inputs so packages can access e.g. inputs.<x>.outPath
  # via callPackage's auto-arg resolution (the /etc/nixos convention).
  inherit inputs;
}
