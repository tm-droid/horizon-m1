#!/bin/zsh
# Zips shaders/makeup-m1 as a shader pack: pack-makeup-m1.sh [output.zip]
set -eu
here="${0:A:h}"
out="${1:-$here/../outputs/tmp/MakeUp-M1.zip}"
out="${out:A}"
/bin/mkdir -p "${out:h}"
tmp="$(/usr/bin/mktemp -d)"
cd "$here/makeup-m1"
/usr/bin/zip -qrX "$tmp/pack.zip" shaders LICENSE Credits README.md README-MakeUp.md -x '*.DS_Store' </dev/null
/bin/mv -f "$tmp/pack.zip" "$out"
/bin/rmdir "$tmp"
echo "$out"
