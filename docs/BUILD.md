# Build on Windows x64

Use Visual Studio 2022 with the C++ workload and Windows SDK, CMake 3.20+, rustup, and Node.js with npm. The Rust toolchain is pinned in `rust-toolchain.toml`. Obtain the VISE 0.8.0 SDK headers from [VISE](https://github.com/letilav0/VISE). Run these commands in PowerShell from the repository root, adjusting the VISE and VODKA paths.

```powershell
$env:VISE_SCRIPTS = (Resolve-Path ../VODKA/scripts).Path
cargo test --workspace --locked
npm ci --ignore-scripts
npm test

$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=home --remap-path-prefix=$((Get-Location).Path)=."
$env:CARGO_PROFILE_RELEASE_DEBUG = "0"
cargo build --release --locked
cmake -S bridge -B build-bridge -G "Visual Studio 17 2022" -A x64 -DVISE_SDK=C:/path/to/VISE/sdk
cmake --build build-bridge --config Release
& ./build-bridge/Release/bridge-test.exe (Resolve-Path target/release/vice_all_you_can_buy.dll).Path (Resolve-Path build-bridge/Release/vice-shop-events.asi).Path
```

Package the DLL under `mods/`, the ASI under `plugins/` and the complete `scripts/` directory. Include the documentation, licenses, notices and corresponding source with the release. The phone catalogue photos are embedded at compile time. No game installation files are needed to compile.

## Previews and checks

- Run `./render-market.ps1` to rasterize both SVG icons into transparent 288 × 288 PNGs, render the sample phone screens and refresh README previews. The game loads the PNGs. The SVG renderer is a development dependency.
- To regenerate the twelve garage cards from the original photos and origins.csv, give `tools/build-garage-textures.ps1` separate `-SourceDirectory` and `-OutputDirectory` paths. See the [crop offsets and checksums](../scripts/vice_estates_photos/origins.csv).
- The optional read-only compatibility test needs `VICE_TITLE_IMAGE` pointing to your locally prepared game image. Run `cargo test --locked --test compatibility -- --ignored --nocapture`.
- The VISE test host can run the [script smoke test](../tests/smoke/vice.test.luau) with the matching Luau plugin, UI kit and native profile. Offline tests cannot verify an actual NPC interaction, purchase or vehicle placement in a live save.
