# Shared fixtures for the installer tests (sourced by s1_instance_test.zsh and run.zsh; not run on its own).
# Everything happens in throwaway folders under /private/tmp; the live Horizon setup is never written, and the game is
# never started. The caller sets ROOT (and REPO) first, then calls setup_root.
#
# Launcher: the real /Applications/Horizon.app (read and exec only) when it exists, else tests/installer/stub-cli.zsh
# in a fabricated Horizon.app. HM1_TEST_STUB=1 forces the stub. A fake release folder with the real layout stands in
# for dist/package.sh's zip (package.sh reads the live launcher folder and copies about 1 GB).
REPO="${REPO:-${HM1_REPO:-${${(%):-%x}:A:h:h:h}}}"
[[ "$ROOT" == /private/tmp/*/* ]] || { print "refusing: ROOT must be under /private/tmp"; exit 2; }
REAL_APP=/Applications/Horizon.app
if [[ -n "${HM1_TEST_STUB:-}" || ! -x "$REAL_APP/Contents/MacOS/horizon-launcher" ]]; then STUB=1; else STUB=0; fi
FAILS=${FAILS:-0}
ok()    { print "PASS  $1"; }
bad()   { print "FAIL  $1"; FAILS=$((FAILS+1)); }
check() { local d=$1; shift; if "$@"; then ok "$d"; else bad "$d"; fi }
info()  { print "INFO  $*"; }
TAG1=native-abc1234-m1-daily7-fix8-aaaa; TAG2=native-abc1234-m1-daily7-fix9-bbbb; TAG3=native-abc1234-m1-daily7-fix10-cccc; BASE=native-abc1234
SHIMDIR="$ROOT/shims"; export HM1_STUB_LOG="$ROOT/stub-calls.log"

# A fabricated Horizon.app whose launcher is the stub.
mkstubapp() {   # <dest.app>
  mkdir -p "$1/Contents/MacOS" "$1/Contents/Resources"
  cp "$REPO/tests/installer/stub-cli.zsh" "$1/Contents/MacOS/horizon-launcher"; chmod +x "$1/Contents/MacOS/horizon-launcher"
  plutil -create xml1 "$1/Contents/Info.plist" && plutil -insert CFBundleShortVersionString -string 9.9.9 "$1/Contents/Info.plist"
}
appcopy() {   # <dest.app>: a launcher app like the one in the release
  if (( STUB )); then mkstubapp "$1"; else cp -c -R "$REAL_APP" "$1" 2>/dev/null || cp -R "$REAL_APP" "$1"; fi
}
setappver() { plutil -replace CFBundleShortVersionString -string "$2" "$1/Contents/Info.plist"; }
appver() { defaults read "$1/Contents/Info.plist" CFBundleShortVersionString; }

# Harmless stand-ins first on PATH for every run: `open` would start the game or the launcher window.
setup_root() {
  rm -rf "$ROOT"; mkdir -p "$ROOT/tmp" "$SHIMDIR"
  print -r -- '#!/bin/zsh
print -r -- "open $*" >> "${HM1_SHIM_LOG:-/dev/null}"; exit 0' > "$SHIMDIR/open"; chmod +x "$SHIMDIR/open"
  [[ "$(PATH="$SHIMDIR:$PATH" command -v open)" == "$SHIMDIR/open" ]] || { print "cannot shim open"; exit 2; }
  (( STUB )) && info "launcher: stub (tests/installer/stub-cli.zsh)" || info "launcher: real $REAL_APP (read and exec only)"
}

PACKMB=${PACKMB:-12}
mkpkg() {   # <tag> <short> <dir> [nopre]: a release folder "Horizon M1" as package.sh lays it out; nopre = game not prepared yet
  local tag=$1 short=$2 d="$3/Horizon M1"
  mkdir -p "$d/game/$tag" "$d/game/$BASE" "$d/extras/settings/config" "$d/extras/minimap" "$d/extras/resourcepacks" "$d/extras/shaderpacks" "$d/LICENSES"
  [[ "${4:-}" == nopre ]] || mkdir -p "$d/game/$tag/.local/horizon-client/26.3"
  appcopy "$d/Horizon.app"
  for t in $tag $BASE; do print '#!/bin/sh' > "$d/game/$t/horizon-client"; chmod +x "$d/game/$t/horizon-client"; done
  [[ "${4:-}" == nopre ]] || print x > "$d/game/$tag/.local/horizon-client/26.3/f"
  printf 'fov:70\nkey_key.jump:key.keyboard.space\nkey_key.sneak:key.keyboard.left.shift\nrenderDistance:6\n' > "$d/extras/settings/options.txt"
  print 'a:1' > "$d/extras/settings/horizon-mods.txt"; print '{}' > "$d/extras/settings/config/m.json"
  print 'pickedShaderPack:' > "$d/extras/horizon-graphics.txt"; print 'zoom=1' > "$d/extras/minimap/settings.ini"
  dd if=/dev/urandom of="$d/extras/resourcepacks/A.zip" bs=1m count=$PACKMB 2>/dev/null
  dd if=/dev/urandom of="$d/extras/resourcepacks/B.zip" bs=1m count=$PACKMB 2>/dev/null
  dd if=/dev/urandom of="$d/extras/shaderpacks/S.zip" bs=1m count=$(( (PACKMB + 5) / 6 )) 2>/dev/null; print 's=1' > "$d/extras/shaderpacks/S.zip.txt"
  print '["vanilla","file/A.zip","file/B.zip"]' > "$d/extras/pack-order.json"
  cp "$REPO/dist/extras/start.sh" "$REPO/dist/extras/play-offline.sh" "$d/extras/"
  sed -e "s/__TAG__/$tag/" -e "s/__BASE__/$BASE/" -e "s/__SHORT__/$short/" "$REPO/dist/install.command" > "$d/Install Horizon M1.command"
  cp "$REPO/dist/uninstall.command" "$d/Uninstall Horizon M1.command"
}

# The launcher command in the throwaway home (read-only use by the tests themselves).
hl() { HOME="$H" HORIZON_LAUNCHER_HOME="$L" HORIZON_HOME="$G" "$APP/Contents/MacOS/horizon-launcher" "$@"; }
mkclean() {   # <name>: a Mac with no Horizon at all (sets H L G APP)
  local b="$ROOT/$1"
  H="$b/home"; L="$H/Library/Application Support/horizon-launcher"; G="$H/Library/Application Support/horizon"; APP="$b/Applications/Horizon.app"
  mkdir -p "$H" "${APP:h}"
}
# A player who already uses Horizon: launcher app, an old build selected and pinned, a world, key binds, servers, an own pack.
mkplayer() {   # <name>  (sets H L G APP)
  mkclean "$1"
  mkdir -p "$H/Applications" "$L/versions/old-build" "$G/saves/World1" "$G/resourcepacks"
  touch "$L/versions/old-build/.installed"
  appcopy "$APP"
  printf 'key_key.jump:key.keyboard.j\nfov:90\nresourcePacks:["vanilla","file/Mine.zip"]\n' > "$G/options.txt"
  print -n 'servers-dat-bytes' > "$G/servers.dat"; print x > "$G/saves/World1/level.dat"; print x > "$G/resourcepacks/Mine.zip"
  print 'name:Playerone' > "$G/horizon-player.txt"
  hl settings selected-version old-build >/dev/null; hl instance version horizon old-build >/dev/null
}
# Answers the installer asks for: full look, offline, player Tester1. A scenario may empty it to test an update.
RUN_ANS=(HM1_LOOK=1 HM1_MODE=2 HM1_NAME=Tester1)
EXTRA_PATH=""   # shim folders a scenario wants in front, colon separated
renv() {   # the environment of every installer run (array RENV); the five paths always point at the throwaway home
  RENV=(HOME="$H" HORIZON_LAUNCHER_HOME="$L" HORIZON_HOME="$G" HM1_APP="$APP" HM1_CLI="$APP/Contents/MacOS/horizon-launcher"
    PATH="${EXTRA_PATH:+$EXTRA_PATH:}$SHIMDIR:$PATH" TMPDIR="$ROOT/tmp" HM1_SHIM_LOG="$ROOT/shim.log" HM1_TEST=1)
}
run_inst() {   # <pkg> [VAR=value...]: the installer in the throwaway home (log in $ROOT/last-install.log)
  local pkg=$1; shift; renv
  env "${RENV[@]}" $RUN_ANS "$@" zsh "$pkg/Install Horizon M1.command" </dev/null >"$ROOT/last-install.log" 2>&1
}
run_inst_bg() {   # like run_inst, in the background (the caller waits)
  run_inst "$@" &
}
run_uninst() {   # <pkg> <answers...>: one answer per prompt
  local pkg=$1; shift; renv
  print -l -- "$@" | env "${RENV[@]}" HM1_TRASH_DIR="$ROOT/trash" zsh "$pkg/Uninstall Horizon M1.command" >"$ROOT/last-uninstall.log" 2>&1
}
# The launcher folder as files with content hashes and as folders; the leases folder is the launcher's own noise.
ldir_state() {   # <outprefix>
  (cd "$L" && find . -type f ! -name .DS_Store ! -path './run-leases/*' | sort | while IFS= read -r f; do print "$(shasum -a 256 < "$f" | cut -c1-16) $f"; done) > "$1.files"
  (cd "$L" && find . -mindepth 1 -type d ! -path './run-leases*' | sort) > "$1.dirs"
}
same_ldir() { diff "$1.files" "$2.files" >/dev/null && diff "$1.dirs" "$2.dirs" >/dev/null; }
inst_block() { hl instance --json list | sed -n "/\"id\": \"$1\",/,/^  }/p" | sed 's/^  },$/  }/'; }
inst_pin() { inst_block "$1" | sed -n 's/^ *"version": "\(.*\)",$/\1/p'; }
kb() { du -sk "$1" | awk '{print $1}'; }
