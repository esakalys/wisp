# Wisp

Wisp is a macOS launcher built in Rust with native AppKit controls. The default build uses Objective-C bindings and excludes GPUI.

## Build and run

With Rust and Xcode installed, run the following from the repository root.

```sh
./build.sh
open build/Wisp.app
```

Press **Command Space** to open Wisp. The menu bar shows **W**. An exclamation point indicates that a shortcut could not be registered. The 750-point-wide panel opens with up to five suggested apps and grows down to fit results, up to 474 points tall. Suggestions use previous Wisp launches and recently active apps. Type to filter. Use Control J or Down to move down and Control K or Up to move up. Headings are skipped. Press Return to act or Escape to dismiss. Click a result to select and run it. Dismissing Wisp keeps unfinished input in memory until you reopen it. Type to replace the selected text or press Right Arrow to edit at the end. Completing an action clears the draft.

| Input | Result |
| --- | --- |
| `apps ` | Apps, with recent apps first |
| `files invoice` | Up to 30 filename matches under your home folder |
| `(15+5)*3` | Press Return to copy 60 |
| `10m to feet`, `1,5 km mi`, `5'11" to cm` | Convert lengths, including feet and inches |
| `5 pounds in kg`, `1 litre to ml`, `1h30min to seconds` | Convert weight, volume and time. Gallons and fluid ounces use US measures |
| `72°F to C`, `60mph to km/h`, `100 sq ft to m²` | Convert temperature, speed and area |
| `100 USD` or `100 EUR` | Convert to EUR by default, or USD when the source is EUR |
| `125 USD to GBP` | Override the target currency using cached European Central Bank reference rates |
| `settings ` | Filter settings by name and press Return to change a setting |

Search groups applications and files separately. When files match, the leading Applications section shows up to five matches. Use `apps ` followed by your query for the full app list. Command Return reveals the selection in Finder. The space after a command matters. With the panel open, **Command comma** goes to settings. Search settings for Quit Wisp to stop a build.

| Selected item | Shortcut | Action |
| --- | --- | --- |
| App or file | Command Return | Reveal in Finder |

## Appearance

Press Command comma and choose Appearance to show the controls until Wisp closes. Adjust them while searching or navigating results. Clear, Frosted, Smoked and Smoked Frost apply material presets. The Selection tab adjusts frost, smoke, blur, saturation, edge light, edge width, corner radius and glide independently. Each tab resets only its own controls. Changes save automatically. Smoke adds a dark tint and Frost adds a white veil. Lower animation durations are faster. Zero disables that animation. Wisp also respects Reduce Motion.

On macOS 26 and later both the panel and selection use NSGlassEffectView. Opacity controls the background tint independently of text and icons. Blur and saturation depend on undocumented glass filter keys. Wisp checks the available keys before applying them. Older systems use a visual effect background and a plain selection. On a Mac with compatible glass filters, run `WISP_CHECK_GLASS=1 benchmarks/run.sh` to test the controls, material and display-linked transitions. Set `WISP_PIXEL_DIR=build` as well to test the rendered panel over a striped background using only the two test windows.

## File search

Wisp builds an in-memory index of accessible filenames and folders under your home directory at launch. Results appear as the scan progresses. Wisp listens for filesystem changes through macOS FSEvents and refreshes affected directories. It skips hidden entries, symbolic links, ~/Library, applications, and common dependency and build folders such as node_modules and target. It does not read file contents or persist the index. macOS may ask for access to protected folders. Disable Files in settings to stop indexing.

Search is case-insensitive. Exact names and matching names without the extension come first, followed by prefixes and other substrings. Run `build/Wisp.app/Contents/MacOS/Wisp --bench-files` for local scan and lookup timings.

## Configuration

Wisp keeps the original AppKit settings and ranking data in `~/Library/Application Support/Wisp AppKit`. Choose Edit configuration, save the JSON and choose Reload configuration. Export and import use the same schema. Change the global shortcut after importing from the other build if running multiple builds. The launch at login setting uses the macOS registration for the particular bundle. Change it in the settings list, not by editing the JSON.

- Set shortcut to a combination such as `ctrl+option+space`. Use lowercase modifier names ctrl, option, shift and cmd with a US physical letter or number key, space or return. Assign shortcuts to the individual search modes in shortcuts.
- Use adaptive to learn selections. Recency works even with learning off.
- Currency rates refresh on launch when calculator is enabled. All three fetch the ECB daily XML without sending search terms. Cached rates can be stale offline. A first launch offline has no exchange rates.

## Verification

Run `benchmarks/run.sh` for shared calculation cases, ranking checks, a 1,000-name synthetic search benchmark and app discovery. Add `--ui` to briefly show the panel, check its default shortcut is free and test editing and dismissal. Quit Wisp before the UI test. No simulated system keystrokes or mouse clicks are needed. Run `python3 benchmarks/idle.py` to launch each app separately and sample resident memory. It uses the current preferences. The search timing excludes rendering and file search. The idle samples exclude child processes and are not a measure of energy use.

### Compare the three builds

The Swift and Rust + GPUI prototypes remain available for comparison. Run `./build.sh all` to build all three, or pass `swift` or `rust` to build an individual prototype. Wisp Swift uses Control Option S. Wisp Rust uses Control Option R. Each has its own settings. The Rust builds share the same engine and macOS services. Use `benchmarks/run.sh --all` for the full suite.

Run `python3 benchmarks/compare.py` from the repository root. Leave the panels untouched for about 30 seconds. This starts fresh child processes in rotating order, measures time to the initial scan and takes physical memory snapshots before opening and 600 ms after hiding. Each build shows an empty search, converts 100 USD to EUR at a fixed test rate, shows its app list and clears the query. The current native build shows suggestions and up to nine rows. The comparison builds have the original seven-row layout. These test instances skip shortcut registration, file search, rate downloads and preference writes. The script terminates only its child processes. Startup timing includes process creation and excludes presentation of the first frame. Memory shortly after launch can differ from long-running idle memory.

For a native panel capture, quit Wisp and run `WISP_CAPTURE_DIR=build "build/Wisp.app/Contents/MacOS/Wisp" --ui-test`. AppKit draws into a bitmap without the live desktop behind the glass.

### GPUI panel resize regression

From the repository root, run `WISP_CAPTURE_DIR=build cargo run --locked --release --manifest-path rust/Cargo.toml --features visual-test -- --ui-test` after building. Leave the field untouched while the test runs. It checks the GPUI viewport at 60, 100, 340 and 60 points and checks for visible text on the final result row. The two PNGs contain the GPUI results layer only. AppKit draws the field, blur and application icons separately. The test uses a fixed exchange rate and skips global shortcut registration.
