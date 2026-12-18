{ pkgs, ... }:
{
  packages = with pkgs; [
    (import ./nix/safe-chain.nix { inherit pkgs; })
    rust-bin.stable."1.100.0".default
    cargo-audit git python3 stdenv.cc shellcheck
  ];
  env = {
    CONTEXT_DEVENV = "1";
    SAFE_CHAIN_MINIMUM_PACKAGE_AGE_HOURS = "48";
    npm_config_ignore_scripts = "true";
  };
  enterShell = ''
    export PATH="$DEVENV_ROOT/cli/bin:$PATH"
  '';
  cachix.enable = false;
  devenv.warnOnNewVersion = false;
}
