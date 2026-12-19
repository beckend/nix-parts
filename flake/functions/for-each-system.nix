{ nixpkgs, systems }:
let
  excluded-systems = [
    "aarch64-darwin"
    "aarch64-linux"
    "x86_64-darwin"
  ];
  filtered-systems = builtins.filter (sys: !builtins.elem sys excluded-systems) (import systems);
in
# This returns a function taking the system as its first argument, so every
# output maps over the same supported set.
nixpkgs.lib.genAttrs filtered-systems
