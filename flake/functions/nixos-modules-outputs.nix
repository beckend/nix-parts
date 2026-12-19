# The NixOS module outputs, assembled from the modules/ tree -- the
# counterpart of /etc/nixos's nixos-configurations-outputs.nix.
#
# `default` imports the whole tree -- every module is opt-in through its
# own enable option -- and the named attributes are the individual
# modules, for precise imports. Adding a module means a new leaf
# directory under modules/nixos, its import line in the tree, and (for
# direct consumption) one attribute here.
{ }:
let
  modules = ../../modules/nixos;
in
{
  nixosModules = {
    default = import modules;
    ssh-agent-switcher = import (modules + "/programs/ssh-agent-switcher");
  };
}
