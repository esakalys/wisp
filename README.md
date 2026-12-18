# Wisp

A macOS launcher written in Rust using AppKit. Press ⌘ Space to switch apps, find files, or do a quick calculation.

## Build

Requires Xcode and [Rust](https://rustup.rs/) with support for the 2024 edition.

```sh
git clone https://github.com/esakalys/wisp.git
cd wisp
./build.sh
open build/Wisp.app
```

If Spotlight already uses ⌘ Space, edit `~/Library/Application Support/Wisp AppKit/settings.json` and change `shortcut` to `ctrl+option+space`. Save and restart Wisp. Press ⌘ , while Wisp is open to access settings and Quit.

## Usage

Start typing to search apps and files together. Use `apps safari` or `files invoice` to narrow the search.

Type calculations and conversions directly into the search bar. For example, `200 * 15%`, `10m to feet`, or `100 USD`. Wisp converts to EUR by default and to USD for euro amounts. You can also specify a currency with `100 USD to GBP`.

| Shortcut | Action |
| --- | --- |
| ↓ / ↑ or ⌃ J / ⌃ K | Move down / up |
| Return | Open the selection or copy the answer |
| ⌘ Return | Show in Finder |
| Esc | Close Wisp and keep the query |
| ⌘ , | Open settings |

## Data

Wisp indexes file and folder names under your home directory in memory. It skips hidden files, `~/Library`, and common build directories. macOS may ask for access to protected folders.

Searches stay on your Mac. Wisp downloads exchange rates from the European Central Bank at launch and caches them alongside settings and app rankings in `~/Library/Application Support/Wisp AppKit/`.

[Development and benchmarks](DEVELOPMENT.md)
