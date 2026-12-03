{
  description = "qmatom — hydrogen atom orbital viewer (ports of Paul Falstad's applet)";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      nativeLibs =
        pkgs: with pkgs; [
          pkg-config
          fontconfig
          freetype
          libxkbcommon
          wayland
          vulkan-loader
          vulkan-headers
          libx11
          libxcb
          libxcursor
          libxrandr
          libxi
          mesa
          libglvnd
        ];
    in
    {
      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            rustc
            cargo
            rustfmt
            clippy
            wasm-bindgen-cli
            lld
            python3
          ] ++ nativeLibs pkgs;
          shellHook = ''
            export LD_LIBRARY_PATH=${pkgs.lib.makeLibraryPath (nativeLibs pkgs)}:$LD_LIBRARY_PATH
          '';
        };
      });

      packages = forAll (pkgs: {
        # static site: index.html + pkg/ (wasm + js glue)
        web = pkgs.rustPlatform.buildRustPackage {
          pname = "qmatom-web";
          version = "0.1.0";
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          doCheck = false;
          nativeBuildInputs = [ pkgs.wasm-bindgen-cli pkgs.lld ];
          buildPhase = ''
            runHook preBuild
            cargo build --release --target wasm32-unknown-unknown -p qmatom
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            mkdir -p $out/pkg
            cp app/index.html $out/
            cp favicon.ico $out/ 2>/dev/null || true
            wasm-bindgen --target web --no-typescript --out-dir $out/pkg \
              --out-name qmatom target/wasm32-unknown-unknown/release/qmatom.wasm
            runHook postInstall
          '';
        };
        # desktop binary
        qmatom = pkgs.rustPlatform.buildRustPackage {
          pname = "qmatom";
          version = "0.1.0";
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          doCheck = false;
          buildInputs = nativeLibs pkgs;
          cargoBuildFlags = [ "-p" "qmatom" ];
        };
        default = self.packages.${pkgs.stdenv.hostPlatform.system}.qmatom;
      });

      apps = forAll (pkgs: {
        default = {
          type = "app";
          program = "${self.packages.${pkgs.stdenv.hostPlatform.system}.qmatom}/bin/qmatom";
        };
      });
    };
}
