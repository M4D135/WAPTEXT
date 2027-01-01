#!/bin/bash
set -eu
# Ce contrôle porte sur les deux appels cargo check MSVC natifs du même run.
python3 -B "$(dirname "$0")/candidat.py" preuve "$1"
echo "types Windows, code 0"
