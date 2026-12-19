{
  for-each-system,
  pkgs-for-system,
  nixpkgs,
}:
for-each-system (
  system:
  let
    pkgs = pkgs-for-system system;
    cores-derivation =
      pkgs.runCommandLocal "get-cpu-cores"
        {
          preferLocalBuild = true;
          allowSubstitutes = false;
        }
        ''
          ${pkgs.uutils-coreutils}/bin/uutils-nproc > $out
        '';
    raw = builtins.readFile cores-derivation;
    cores = nixpkgs.lib.toIntBase10 (nixpkgs.lib.trim raw);
  in
  if cores < 1 then 1 else cores
)
