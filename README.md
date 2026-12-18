# Wisp

A keyboard-driven macOS launcher built in Rust with native AppKit controls.

Press **⌘ Space** to see your most-used apps. Start typing to switch apps, find a file, or calculate an answer. Press **Return** to open the selection or copy the answer.

## Build and run

You’ll need macOS, Xcode, and a [Rust toolchain](https://rustup.rs/) with support for the 2024 edition.

```sh
git clone https://github.com/esakalys/wisp.git
cd wisp
./build.sh
open build/Wisp.app
```

The build script creates a locally signed app. To keep it in Applications, quit Wisp, move `build/Wisp.app` to Applications, and open it from there. You can enable **Launch at login** in Wisp’s settings.

**If ⌘ Space opens Spotlight or another launcher**, click **W** in the menu bar to open settings. Choose **Edit configuration**, set `"shortcut": "ctrl+option+space"`, save the file, then choose **Reload configuration**. A **!** beside the W means a shortcut failed to register.

## Try it

| Type | What happens |
| --- | --- |
| `saf` | Search apps and filenames in separate sections |
| `apps saf` | Search only applications |
| `files invoice` | Find matching files and folders |
| `(15 + 5) * 3` | Calculate 60 |
| `10m to feet` | Convert metres to feet |
| `5'11" to cm` | Convert a height to 180.34 cm |
| `1,5 km mi` | Convert kilometres to miles using a decimal comma |
| `1h30min to seconds` | Convert a duration to 5,400 seconds |
| `100 USD` | Convert US dollars to euros |
| `100 EUR` | Convert euros to US dollars |
| `125 USD to GBP` | Choose a different target currency |

Unit conversions cover length, weight, volume, time, temperature, speed, and area. You can use names or abbreviations, with or without a space after the number. Gallons and fluid ounces use US measures.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| ⌘ Space | Show or hide Wisp |
| ↓ / ↑ or ⌃ J / ⌃ K | Move down or up, skipping section headings |
| Return | Open an app or file, or copy a result |
| ⌘ Return | Reveal the selected app or file in Finder |
| Esc | Dismiss Wisp and keep the current query |
| ⌘ , | Open settings |

When you reopen Wisp, your unfinished query is selected. Type to replace it or press **→** to continue editing. Opening a result or copying an answer clears the draft.

## Search and privacy

- **Suggestions** combine recent app activity with launches through Wisp. Turn off **Adaptive ranking** to stop learning query preferences.
- **File search** builds an in-memory index of accessible filenames and folders under your home directory. Results appear during the scan and update as files change. Wisp skips hidden entries, symbolic links, `~/Library`, app bundles, and common build and dependency directories. It indexes names only and rebuilds the index at launch.
- **Folder access** is optional. macOS may ask for permission to search protected folders. Decline to exclude a folder, or turn off **Enable files** to stop indexing.
- **Currency rates** come from the European Central Bank. Wisp requests the daily rate table at launch when the calculator is enabled. Queries stay on your Mac. Offline conversions use the last saved rates and need at least one successful download.
- **Local data** includes settings, app ranking history, and cached rates in `~/Library/Application Support/Wisp AppKit/`. Unfinished queries stay in memory.

## Appearance

Open **Settings → Appearance** to adjust the panel and selection independently. Tune blur, smoke, frost, grain, edge lighting, shadows, and animation timing. Changes save automatically. Wisp respects Reduce Motion.

On macOS 26 and later, Wisp uses Liquid Glass for the panel and selection. Blur and saturation rely on undocumented filter keys and may vary by macOS version. Older systems use a visual effect background and a plain selection.

## Development

The default build uses Rust and AppKit. The repository also includes the original Swift and Rust + GPUI prototypes for comparison.

See the [development guide](DEVELOPMENT.md) for tests, benchmarks, and instructions for comparing all three builds.
