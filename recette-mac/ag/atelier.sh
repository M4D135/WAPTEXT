#!/bin/bash
set -eu
. "$(dirname "$0")/env.sh" "$1"
cd "$RACINE"
code=0
CARGO_TARGET_DIR="$CIBLE/atelier" cargo test --locked --manifest-path Atelier/Cargo.toml > "$TMPDIR/atelier.log" 2>&1 || code=$?
echo "$code" > "$TMPDIR/atelier.code"
grep -E '^error|^test result|FAILED|panicked' "$TMPDIR/atelier.log" | cut -c1-200
exit "$code"
