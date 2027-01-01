# Un runner Mac par révision, un seul répertoire CARGO_TARGET_DIR par outil.
export SP="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export RACINE="$(cd "${1:?arbre requis}" && pwd)"
export CIBLE="$RUNNER_TEMP/cible"
export CARGO_TARGET_DIR="$CIBLE" CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
export NODE_PATH="$SP/js/node_modules" CHROME="$SP/ag/chrome-sans-gpu.sh"
export TMPDIR="$SP/tmp/$(basename "$RACINE")"
mkdir -p "$TMPDIR"
