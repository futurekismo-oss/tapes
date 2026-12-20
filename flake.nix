{
  description = "Tapes v2 - Atomic per-target dotfile switcher";

  nixConfig = {
    extra-substituters = [
      "https://tapes.cachix.org"
    ];
    extra-trusted-public-keys = [
      "tapes.cachix.org-1:7kG+f53cmbxxASjiOPF9il5CQbNOVtgm676ld0lwP7U="
    ];
  };

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

      forAllSystems = nixpkgs.lib.genAttrs systems;
      pkgsFor = system: nixpkgs.legacyPackages.${system};
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
          tapes-src = pkgs.callPackage ./nix/package.nix { };
        in
        {
          default = tapes-src;
          tapes = tapes-src;
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
        in
        {
          default = pkgs.mkShell {
            inputsFrom = [ self.packages.${system}.default ];
          };
        }
      );

      overlays =
        let
          overlay = final: prev: {
            tapes = prev.callPackage ./nix/package.nix { };
          };
        in
        {
          default = overlay;
          tapes = overlay;
        };
    };
}
