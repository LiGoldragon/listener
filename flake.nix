{
  description = "Listener version one: capture, hearing, delivery, and its Matrix";
  inputs.base.url = "github:LiGoldragon/build-base";
  outputs = { self, base }:
    let
      checkedMembers = check: {
        listener-emission = check "listener-emission" [ "datom" "emitting" ];
        listener-recording = check "listener-recording" [ "datom" ];
        listener-memory = check "listener-memory" [ ];
      };
      arguments = {
        cargoNix = ./Cargo.nix;
        memberChecks = { check, ... }: checkedMembers check;
        extraChecks =
          { check, pkgs, toolchain, ... }:
          let
            members = checkedMembers check;
          in
          {
            listener-emission-generated = members.listener-emission;
            listener-recording-generated = members.listener-recording;
            listener-memory-generated = members.listener-memory;
            fmt = pkgs.runCommand "listener-format" { nativeBuildInputs = [ toolchain ]; } ''
              find ${./crates} -type f -name '*.rs' ! -name generated.rs ! -path '*/generated/*' \
                -print0 | xargs -0 rustfmt --edition 2024 --check
              touch "$out"
            '';
            listener-paste = pkgs.callPackage ./paste/listener-paste.nix { };
          };
      };
      workspace = base.lib.workspaceOutputs arguments;

      # The development shell compiles every crate the Nix build compiles, so
      # it carries what the base's crate overrides give each of them, read
      # from the same overrides the crate build applies.
      shellWithCrateInputs =
        system: shell:
        let
          crateOverrides = base.lib.contexts.${system}.crateOverrides;
          crates = builtins.attrValues (base.lib.workspace.${system} arguments).workspace.internal.crates;
          overridden = builtins.filter (crate: crateOverrides ? ${crate.crateName}) crates;
          given = map (crate: crateOverrides.${crate.crateName} crate) overridden;
          inputs = name: builtins.concatMap (attributes: attributes.${name} or [ ]) given;
        in
        shell.overrideAttrs (old: {
          nativeBuildInputs = (old.nativeBuildInputs or [ ]) ++ inputs "nativeBuildInputs";
          buildInputs = (old.buildInputs or [ ]) ++ inputs "buildInputs";
        });
    in
    workspace
    // {
      packages = builtins.mapAttrs (
        system: packages:
        packages
        // {
          listener-paste = base.inputs.nixpkgs.legacyPackages.${system}.callPackage ./paste/listener-paste.nix { };
        }
      ) workspace.packages;
      devShells = builtins.mapAttrs (
        system: shells: shells // { default = shellWithCrateInputs system shells.default; }
      ) workspace.devShells;
    };
}
