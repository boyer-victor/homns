{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      systems = [
        "aarch64-linux"
        "x86_64-linux"
        "aarch64-darwin"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          rustPlatform = pkgs.makeRustPlatform {
            cargo = toolchain;
            rustc = toolchain;
          };
          wasmFeatures = "--enable-bulk-memory --enable-sign-ext --enable-mutable-globals --enable-nontrapping-float-to-int --enable-reference-types --enable-multivalue";
        in
        {
          default = rustPlatform.buildRustPackage {
            pname = "homns";
            version = "0.1.0";
            src = self;
            cargoLock.lockFile = ./Cargo.lock;

            nativeBuildInputs = [
              pkgs.wasm-bindgen-cli_0_2_126
              pkgs.binaryen
              pkgs.makeWrapper
            ];

            buildPhase = ''
              runHook preBuild
              cargo build --offline --frozen -p homns-web --profile wasm-release --target wasm32-unknown-unknown
              wasm-bindgen target/wasm32-unknown-unknown/wasm-release/homns_web.wasm \
                --out-dir static/web --target web --no-typescript
              wasm-opt -Oz ${wasmFeatures} --strip-debug --strip-producers \
                static/web/homns_web_bg.wasm -o static/web/homns_web_bg.wasm
              cargo build --offline --frozen -p homns-server --release
              runHook postBuild
            '';

            checkPhase = ''
              runHook preCheck
              cargo test --offline --frozen -p homns -p homns-server
              runHook postCheck
            '';

            installPhase = ''
              runHook preInstall
              install -Dm755 target/release/homns-server "$out/bin/homns-server"
              mkdir -p "$out/share/homns"
              cp -r static "$out/share/homns/static"
              wrapProgram "$out/bin/homns-server" --set-default STATIC_DIR "$out/share/homns/static"
              runHook postInstall
            '';

            meta.mainProgram = "homns-server";
          };
        }
      );

      nixosModules.default =
        {
          config,
          lib,
          pkgs,
          ...
        }:
        let
          cfg = config.services.homns;
        in
        {
          options.services.homns = {
            enable = lib.mkEnableOption "homns server";
            package = lib.mkOption {
              type = lib.types.package;
              default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
            };
            bind = lib.mkOption {
              type = lib.types.str;
              default = "127.0.0.1:3210";
            };
            recordsDir = lib.mkOption {
              type = lib.types.str;
            };
            rows = lib.mkOption {
              type = lib.types.int;
              default = 256;
            };
            colsPerRecord = lib.mkOption {
              type = lib.types.int;
              default = 16;
            };
          };

          config = lib.mkIf cfg.enable {
            systemd.services.homns = {
              wantedBy = [ "multi-user.target" ];
              after = [ "network-online.target" ];
              wants = [ "network-online.target" ];
              environment = {
                BIND = cfg.bind;
                RECORDS_DIR = cfg.recordsDir;
                ROWS = toString cfg.rows;
                COLS_PER_RECORD = toString cfg.colsPerRecord;
              };
              serviceConfig = {
                ExecStart = lib.getExe cfg.package;
                KillSignal = "SIGINT";
                Restart = "on-failure";
                DynamicUser = true;
                NoNewPrivileges = true;
                CapabilityBoundingSet = "";
                AmbientCapabilities = "";
                ProtectSystem = "strict";
                ProtectHome = true;
                PrivateTmp = true;
                PrivateDevices = true;
                PrivateUsers = true;
                ProtectKernelTunables = true;
                ProtectKernelModules = true;
                ProtectKernelLogs = true;
                ProtectControlGroups = true;
                ProtectClock = true;
                ProtectHostname = true;
                ProtectProc = "invisible";
                ProcSubset = "pid";
                RestrictAddressFamilies = [
                  "AF_INET"
                  "AF_INET6"
                ];
                RestrictNamespaces = true;
                RestrictRealtime = true;
                RestrictSUIDSGID = true;
                LockPersonality = true;
                MemoryDenyWriteExecute = true;
                SystemCallArchitectures = "native";
                SystemCallFilter = [
                  "@system-service"
                  "~@privileged"
                  "~@resources"
                ];
                UMask = "0077";
                MemoryMax = "256M";
                TasksMax = 1024;
                LimitNOFILE = 4096;
              };
            };
          };
        };
    };
}
