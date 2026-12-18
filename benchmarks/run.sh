#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
exe=build/Wisp.app/Contents/MacOS/Wisp
"$exe" --bench benchmarks/cases.tsv
"$exe" --smoke
if [[ ${1:-} == --ui ]]; then
    "$exe" --ui-test
fi
