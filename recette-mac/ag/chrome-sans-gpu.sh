#!/bin/bash
# Chrome des essais sans accélération graphique : chaque lancement recompilait ses shaders Metal.
exec "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --disable-gpu "$@"
