#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
exe="build/Wisp Rust.app/Contents/MacOS/WispRust"
"$exe" --bench benchmarks/cases.tsv
"$exe" --smoke
