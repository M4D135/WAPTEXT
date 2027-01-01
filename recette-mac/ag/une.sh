#!/bin/bash
set -eu
if node "$2" > "$1/$2.log" 2>&1; then
  echo "ok $2"
else
  echo "ECHEC $2"
fi
