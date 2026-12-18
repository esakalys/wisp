# Testing Wisp

Run these commands from the repository root on macOS.

```sh
./build.sh
cargo test --locked --release --manifest-path rust/Cargo.toml --target-dir rust/target-appkit
benchmarks/run.sh
build/Wisp.app/Contents/MacOS/Wisp --bench-files
```

The file benchmark scans accessible names under your home folder and reports median and 95th-percentile lookup times. For native glass and animation checks on a supported Mac, run `WISP_CHECK_GLASS=1 WISP_PIXEL_DIR=build benchmarks/run.sh`.

The smoke test checks calculation results, app ranking, and panel layout. Quit Wisp before running `benchmarks/run.sh --ui` so the test can register the global shortcut.

To capture the panel without the desktop behind it, run `WISP_CAPTURE_DIR=build benchmarks/run.sh`.
