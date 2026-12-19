# Collects the overlay set this flake provides.
#
# /etc/nixos merges the overlays of its standalone-flake inputs here as
# well; nix-parts has only the local one today.
{
  inputs,
  numCpuCores,
}:
let
  # The one overlay: the package namespace (see overlays/default.nix).
  overlays = [ (import ../../overlays { inherit inputs numCpuCores; }) ];
in
{
  # The overlays as a list of functions, for pkgs-for-system.
  inherit overlays;

  # The flake output: named overlays for consumption from other flakes.
  overlays-merged = {
    default = import ../../overlays { inherit inputs numCpuCores; };
  };
}
