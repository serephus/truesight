{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    crate2nix = {
      url = "github:nix-community/crate2nix";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.cachix.inputs.nixpkgs.follows = "nixpkgs";
    };
    nixit = {
      url = "github:serephus/nixit";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.flake-utils.follows = "flake-utils";
      inputs.rust-overlay.follows = "rust-overlay";
      inputs.crate2nix.follows = "crate2nix";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
      nixit,
      rust-overlay,
      crate2nix,
      ...
    }:
    let
      buildInfo = {
        gitSha =
          let
            dirty = self.dirtyShortRev or null;
            clean = self.shortRev or null;
          in
          if dirty != null then
            dirty
          else if clean != null then
            clean
          else
            "unknown";
        buildDate = self.lastModifiedDate or "unknown";
      };
    in
    {
      githubRepositories.truesight = nixit.lib.githubRepository {
        owner = "serephus";
        name = "truesight";

        description = "Dota 2 hero strength ratings from the public ranked match stream";
        homepage = "https://truesight.sereph.us";
        topics = [
          "rust"
          "dota2"
          "truesight"
        ];
        visibility = "public";

        features = {
          wiki.enable = false;
          issues.enable = true;
          projects.enable = false;
          discussions.enable = false;
        };

        is_template = false;
        is_archived = false;

        pull = {
          merge.enable = true;
          squash.enable = false;
          rebase.enable = false;
          auto_merge = true;
          delete_branch_on_merge = true;
          update_branch = true;
        };

        actions = {
          enable = true;
          policy = "all";
          default_token_permissions = "read";
          allow_pr_approval = false;
        };

        rulesets = {
          default = {
            enforcement = "active";
            conditions.ref_name.include = [ "~DEFAULT_BRANCH" ];
            rules = [
              { type = "deletion"; }
              { type = "non_fast_forward"; }
            ];
          };
          pr = {
            enforcement = "active";
            bypass_actors = [
              {
                actor_id = 10562;
                actor_type = "integration";
                bypass_mode = "exempt";
              }
            ];
            conditions.ref_name.include = [ "~DEFAULT_BRANCH" ];
            rules = [
              {
                type = "required_status_checks";
                parameters = {
                  do_not_enforce_on_create = true;
                  strict_required_status_checks_policy = true;
                  required_status_checks = [
                    { "context" = "ubuntu-latest-x86_64-unknown-linux-gnu-nightly"; }
                    { "context" = "ubuntu-latest-x86_64-unknown-linux-gnu-stable"; }
                    { "context" = "Mergify Merge Protections"; integration_id = 10562; }
                  ];
                };
              }
            ];
          };
        };
      };

      nixosModules.default =
        { pkgs, ... }:
        {
          imports = [ ./nix/module.nix ];
          _module.args.crate2nixTools = crate2nix.tools.${pkgs.stdenv.hostPlatform.system};
          _module.args.truesightBuild = buildInfo;
          _module.args.truesightRustBuild =
            (pkgs.extend (import rust-overlay)).rust-bin.stable.latest.minimal;
        };
    }
    // flake-utils.lib.eachDefaultSystem (
      system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
        };
        rust = pkgs.rust-bin.stable.latest.default.override {
          extensions = [
            "rust-src"
            "rustfmt"
            "clippy"
            "rust-analyzer"
          ];
        };
        rustBuild = pkgs.rust-bin.stable.latest.minimal;
        truesight = pkgs.callPackage ./nix/package.nix {
          crate2nixTools = crate2nix.tools.${system};
          inherit rustBuild;
          inherit (buildInfo) gitSha buildDate;
        };
      in
      {
        packages.default = truesight;
        defaultPackage = truesight;
        devShell =
          with pkgs;
          mkShell {
            name = "truesight";
            buildInputs = [
              rust
              clickhouse
              curl
              jq
            ];
          };
      }
    );
}
