# The package set for one system: nixpkgs with the nix-parts overlay
# applied.
#
# /etc/nixos's version also cherry-picks from a second, stable nixpkgs
# tree and carries a pkgs-config (unfree policy); nothing here needs
# either yet.
{
  nixpkgs,
  overlays,
}:
system:
import nixpkgs {
  inherit system;
  inherit overlays;
}
