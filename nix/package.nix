{
  lib,
  pkgs,
  crate2nixTools,
  rustBuild ? null,
  gitSha ? "unknown",
  buildDate ? "unknown",
}:
let
  src = lib.cleanSourceWith {
    src = ../.;
    filter =
      path: _type:
      let
        name = baseNameOf (toString path);
      in
      name != "target"
      && name != "truesight.redb"
      && name != ".direnv"
      && name != "example.json"
      && name != "result";
  };

  cargoNix = pkgs.callPackage (crate2nixTools.generatedCargoNix {
    name = "truesight";
    inherit src;
  }) (
    lib.optionalAttrs (rustBuild != null) {
      buildRustCrateForPkgs = pkgs':
        pkgs'.buildRustCrate.override {
          rustc = rustBuild;
          cargo = rustBuild;
        };
    }
  );
in
cargoNix.rootCrate.build.overrideAttrs (previous: {
  TRUESIGHT_GIT_SHA_OVERRIDE = gitSha;
  TRUESIGHT_BUILD_DATE_OVERRIDE = buildDate;

  meta = (previous.meta or { }) // {
    description = "Dota 2 hero strength ratings from public ranked matches";
    homepage = "https://github.com/serephus/truesight";
    license = {
      shortName = "GLWTPL";
      spdxId = "GLWTPL";
      fullName = "GLWT (Good Luck With That) Public License";
      url = "https://github.com/serephus/truesight/blob/main/LICENSE";
      free = true;
      redistributable = true;
    };
    mainProgram = "truesight";
    platforms = lib.platforms.linux;
  };
})
