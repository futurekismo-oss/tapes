# Nix

## Try it

```sh
nix run github:futurekismo-oss/tapes
```

## Binary cache
 
| | |
|---|---|
| Substituter | `https://tapes.cachix.org` |
| Public key | `tapes.cachix.org-1:7kG+f53cmbxxASjiOPF9il5CQbNOVtgm676ld0lwP7U=` |
 
**Imperative:** the flake declares the cache in `nixConfig`, so Nix asks
whether to trust it the first time you use the flake. Answer `y` to both
`extra-substituters` and `extra-trusted-public-keys`.
 
**Declarative (NixOS):** add it to your system config so there is no prompt:
 
```nix
nix.settings = {
  extra-substituters = [ "https://helix.cachix.org" ];
  extra-trusted-public-keys = [
    "tapes.cachix.org-1:7kG+f53cmbxxASjiOPF9il5CQbNOVtgm676ld0lwP7U="
  ];
};
```
 

## Install declaratively (flake)

## Configuration.nix

```nix
# flake.nix
{
  inputs.tapes.url = "github:futurekismo-oss/tapes";
 
  outputs = { nixpkgs, tapes, ... }: {
    nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
      modules = [
        ({ pkgs, ... }: {
          environment.systemPackages = [ tapes.packages.${pkgs.stdenv.hostPlatform.system}.default ];
        })
      ];
    };
  };
}
```

## Home Manager

```nix
# flake.nix
{
  inputs.tapes.url = "github:futurekismo-oss/tapes";

  outputs = { nixpkgs, tapes, ... }: {
    homeConfigurations.myhost = home-manager.lib.homeManagerConfiguration {
      modules = [
        ({ pkgs, ... }: {
          home.packages = [ tapes.packages.${pkgs.stdenv.hostPlatform.system}.default ];
        })
      ];
    };
  };
}
```
 
With the overlay (`pkgs.tapes`):
 
```nix
nixpkgs.overlays = [ tapes.overlays.default ];
environment.systemPackages = [ pkgs.tapes ];
```
