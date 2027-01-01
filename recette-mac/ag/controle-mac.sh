#!/bin/bash
set -euo pipefail
n=$1
case "$n" in 31|32|33|34) ;; *) exit 2 ;; esac
cd "$(dirname "$0")/.."
df -h "$RUNNER_TEMP"
[ -x "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" ]
chmod +x ag/chrome-sans-gpu.sh
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --no-self-update
python3 -B ag/candidat.py source "$n"
mkdir -p js
npm install --prefix "$PWD/js" --no-audit --no-fund --ignore-scripts --no-save playwright@1.66.1
python3 -B ag/tout.py "$RUNNER_TEMP/c$n"
python3 -B ag/candidat.py bilan "$n"
