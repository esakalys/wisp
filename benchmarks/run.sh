#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
apps=(AppKit)
if [[ " $* " == *" --all "* ]]; then apps+=(Swift Rust); fi
for app in "${apps[@]}";do
 exe="build/Wisp $app.app/Contents/MacOS/Wisp$app"
 if [ "$app" = AppKit ]; then exe=build/Wisp.app/Contents/MacOS/Wisp; fi
 "$exe" --bench benchmarks/cases.tsv
 "$exe" --smoke
 if [[ " $* " == *" --ui "* ]];then "$exe" --ui-test;fi
done
