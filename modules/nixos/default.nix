# NixOS parts, one module per leaf directory, imported down the chain
# (default.nix -> programs -> ...). Consumed via
# inputs.nix-parts.nixosModules.default (everything, each module opt-in
# through its own enable option) or the individual named module.
{
  imports = [
    ./programs
  ];
}
