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
  numCpuCores,
}:
final: prev:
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
  #
  # MERGE with what the host set already carries instead of replacing:
  # `inherit inputs` clobbers a host set's own flake inputs (a shallow
  # // per attribute), and nexus-trade's dev containers read
  # inputs.nix-snapshotter from theirs -- clobbered sets eval with
  # "attribute 'nix-snapshotter' missing". Host inputs win on key
  # conflicts; ours (nixpkgs via follows, systems) are the same bytes
  # or absent on their side.
  inputs = (prev.inputs or { }) // inputs;

  # The machine's real core count (per system), for packages that scale
  # their build or runtime parallelism to the host -- ai-agent-base's
  # logic, adopted. Exposed as a per-system attrset, keyed by the system
  # string; see flake/evaluations/for-each-system/num-cpu-cores.nix.
  inherit numCpuCores;
}
