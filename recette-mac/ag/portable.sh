#!/bin/bash
set -eu
. "$(dirname "$0")/env.sh" "$1"
cd "$RACINE/Rust"
cargo build --locked --bin waptext-cli > "$TMPDIR/portable.log" 2>&1
cp "$CIBLE/debug/waptext-cli" "$TMPDIR/waptext-cli"
python3 -B "$RACINE/Tests/portable.py" "$TMPDIR/waptext-cli"
"$TMPDIR/waptext-cli" --json help > "$TMPDIR/commandes.json"
python3 -B - "$TMPDIR/commandes.json" "$RACINE/Tests/commandes.json" <<'PY'
import json,sys
from pathlib import Path
a,b=[json.loads(Path(i).read_text(encoding='utf-8')) for i in sys.argv[1:]]
if not b or a['data']['commands']!=b:
    sys.exit('Les commandes diffèrent')
print('commandes',len(b),'identiques')
PY
echo 0 > "$TMPDIR/portable.code"
echo 'code 0'
