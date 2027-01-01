#!/bin/bash
set -eu
. "$(dirname "$0")/env.sh" "$1"
shift
export WX_BANC="$(cat "$TMPDIR/banc.txt")"
test -x "$WX_BANC"
cd "$RACINE/Tests"
if [ "$#" = 0 ]; then set -- test-*.js; fi
out=$(mktemp -d "$TMPDIR/js-XXXXXXXX")
ln -sfn "$out" "$TMPDIR/js"
printf '%s\n' "$@" | xargs -P "${JOBS:-2}" -n 1 bash "$SP/ag/une.sh" "$out" > "$out/bilan.txt"
echo "réussies : $(grep -c '^ok' "$out/bilan.txt") sur $#"
grep '^ECHEC ' "$out/bilan.txt" || :
