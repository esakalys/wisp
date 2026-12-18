# Testing Wisp

Run these commands from the repository root on macOS.

```sh
./build.sh
cargo test --locked --release --manifest-path rust/Cargo.toml --target-dir rust/target-appkit
benchmarks/run.sh
build/Wisp.app/Contents/MacOS/Wisp --bench-files
```

The file benchmark scans accessible names under your home folder and reports median and 95th-percentile lookup times. For native glass and animation checks on a supported Mac, run `WISP_CHECK_GLASS=1 WISP_PIXEL_DIR=build benchmarks/run.sh`.

Run `benchmarks/run.sh` for shared calculation cases, ranking checks, a 1,000-name synthetic search benchmark and app discovery. Add `--ui` to briefly show the panel, check its default shortcut is free and test editing and dismissal. Quit Wisp before the UI test. No simulated system keystrokes or mouse clicks are needed. Run `python3 benchmarks/idle.py` to launch each app separately and sample resident memory. It uses the current preferences. The search timing excludes rendering and file search. The idle samples exclude child processes and are not a measure of energy use.

## Compare the three builds

The Swift and Rust + GPUI prototypes remain available for comparison. Run `./build.sh all` to build all three, or pass `swift` or `rust` to build an individual prototype. Wisp Swift uses Control Option S. Wisp Rust uses Control Option R. Each has its own settings. The Rust builds share the same engine and macOS services. Use `benchmarks/run.sh --all` for the full suite.

Run `python3 benchmarks/compare.py` from the repository root. Leave the panels untouched for about 30 seconds. This starts fresh child processes in rotating order, measures time to the initial scan and takes physical memory snapshots before opening and 600 ms after hiding. Each build shows an empty search, converts 100 USD to EUR at a fixed test rate, shows its app list and clears the query. The current native build shows suggestions and up to nine rows. The comparison builds have the original seven-row layout. These test instances skip shortcut registration, file search, rate downloads and preference writes. The script terminates only its child processes. Startup timing includes process creation and excludes presentation of the first frame. Memory shortly after launch can differ from long-running idle memory.

For a native panel capture, quit Wisp and run `WISP_CAPTURE_DIR=build "build/Wisp.app/Contents/MacOS/Wisp" --ui-test`. AppKit draws into a bitmap without the live desktop behind the glass.

## GPUI panel resize regression

From the repository root, run `WISP_CAPTURE_DIR=build cargo run --locked --release --manifest-path rust/Cargo.toml --features visual-test -- --ui-test` after building. Leave the field untouched while the test runs. It checks the GPUI viewport at 60, 100, 340 and 60 points and checks for visible text on the final result row. The two PNGs contain the GPUI results layer only. AppKit draws the field, blur and application icons separately. The test uses a fixed exchange rate and skips global shortcut registration.
