#!/bin/bash
set -eu
. "$(dirname "$0")/env.sh" "$1"
cd "$RACINE/Rust"
bins=(--bin assembler --bin waptext-cli --bin waptext)
if [ -f src/bin/distribution.rs ] && [ -f src/bin/distribution/guides.rs ]; then
  bins+=(--bin distribution)
fi
code=0
WX_FIXTURES="$RACINE/Tests/vues.json" RUST_TEST_THREADS=3 cargo test --locked --no-fail-fast --lib "${bins[@]}" >"$TMPDIR/rust.log" 2>&1 || code=$?
echo "$code" > "$TMPDIR/rust.code"
b=$(sed -n 's/.*Running unittests src\/lib.rs (\(.*\))/\1/p' "$TMPDIR/rust.log" | head -1)
if [ -n "$b" ]; then
  case "$b" in /*) ;; *) b="$RACINE/Rust/$b" ;; esac
  test -x "$b" && echo "$b" > "$TMPDIR/banc.txt"
fi
grep -E '^(error|test result)|FAILED' "$TMPDIR/rust.log" | cut -c1-200 | head -40
test -s "$RACINE/Tests/vues.json" && test -s "$RACINE/Tests/arbre-ad.json" || exit 1
exit "$code"
