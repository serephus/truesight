{ lib, pkgs, ... }:
let
  cargoNix = import ../Cargo.nix { inherit pkgs; };
in
cargoNix.rootCrate.build.overrideAttrs (previous: {
  src = lib.cleanSourceWith {
    src = ../.;
    filter =
      path: _type:
      let
        name = baseNameOf (toString path);
      in
      name != "target"
      && name != ".clickhouse"
      && name != ".direnv"
      && name != "example.json"
      && name != "result";
  };

  meta = (previous.meta or { }) // {
    description = "Dota 2 hero strength ratings from public ranked matches";
    homepage = "https://github.com/serephus/truesight";
    license = lib.licenses.mit;
    mainProgram = "truesight";
    platforms = lib.platforms.linux;
  };
})
