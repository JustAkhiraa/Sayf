{
  description = "Sayf, les utilitaires du terminal dans un seul binaire";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs, ... }:
    let
      systems = [ "aarch64-darwin" "x86_64-darwin" "aarch64-linux" "x86_64-linux" ];
    in {
      checks.x86_64-linux.sayf-vm =
        let pkgs = nixpkgs.legacyPackages.x86_64-linux;
        in pkgs.testers.runNixOSTest {
          name = "sayf-profile";
          nodes.machine = { ... }: {
            environment.systemPackages = [ self.packages.x86_64-linux.sayf ];
            system.extraDependencies = [ pkgs.hello pkgs.tree ];
            nix.settings.experimental-features = [ "nix-command" "flakes" ];
            users.users.tester = { isNormalUser = true; };
            virtualisation.memorySize = 1536;
          };
          testScript = ''
            machine.start()
            machine.wait_for_unit("multi-user.target")
            def run(command):
                return machine.succeed("su - tester -c '" + command + "'")
            run("sf --version")
            run("sf u --dry-run | grep profile")
            run("sf i nixpkgs#hello --dry-run | grep hello")
            run("nix --offline profile install ${pkgs.hello}")
            run("nix --offline profile install ${pkgs.tree}")
            run("test -x ~/.nix-profile/bin/tree")
            run("sf undo")
            run("test -x ~/.nix-profile/bin/tree")
            run("sf undo --apply")
            run("test -x ~/.nix-profile/bin/hello")
            run("test ! -e ~/.nix-profile/bin/tree")
          '';
        };
      packages = nixpkgs.lib.genAttrs systems (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          manifest = builtins.fromTOML (builtins.readFile ./Cargo.toml);
          sayf = pkgs.rustPlatform.buildRustPackage {
            pname = manifest.package.name;
            inherit (manifest.package) version;
            src = pkgs.lib.fileset.toSource {
              root = ./.;
              fileset = pkgs.lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./tests ./scripts/install.sh ./scripts/install.ps1 ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            nativeCheckInputs = [ pkgs.git ];
            meta.mainProgram = "sf";
          };
        in {
          inherit sayf;
          default = sayf;
        });
    };
}
