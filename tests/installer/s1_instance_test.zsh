#!/bin/zsh
# Installer profile test: "Horizon M1" in its own launcher instance (HM1_PROFILE=instance) versus the player's
# default instance (HM1_PROFILE=default). Runs only in throwaway folders under /private/tmp, with the real launcher
# binary (read and exec only) and a fake build; never starts the game. Usage: tests/installer/s1_instance_test.zsh
# Prints PASS/FAIL per check and INFO rows for the comparison. Exit 1 on any FAIL.
# A fake release folder stands in for dist/package.sh's zip: package.sh reads the live launcher folder and copies
# about 1 GB, and the structural test needs only the same layout.
set -u
REPO="${HM1_REPO:-${0:A:h:h:h}}"
ROOT="${HM1_TEST_ROOT:-/private/tmp/claude-503/s1/inst-test}"
[[ "$ROOT" == /private/tmp/*/* ]] || { print "refusing: ROOT must be under /private/tmp"; exit 2; }
REAL_APP=/Applications/Horizon.app
[[ -x "$REAL_APP/Contents/MacOS/horizon-launcher" ]] || { print "no launcher at $REAL_APP"; exit 2; }
FAILS=0
ok()    { print "PASS  $1"; }
bad()   { print "FAIL  $1"; FAILS=$((FAILS+1)); }
check() { local d=$1; shift; if "$@"; then ok "$d"; else bad "$d"; fi }
info()  { print "INFO  $*"; }

rm -rf "$ROOT"; mkdir -p "$ROOT"
TAG1=native-abc1234-m1-daily7-fix8-aaaa; TAG2=native-abc1234-m1-daily7-fix9-bbbb; BASE=native-abc1234

mkpkg() {   # <tag> <short> <dir>
  local tag=$1 short=$2 d="$3/Horizon M1"
  mkdir -p "$d/game/$tag/.local/horizon-client/26.3" "$d/game/$BASE" "$d/extras/settings/config" "$d/extras/minimap" "$d/extras/resourcepacks" "$d/extras/shaderpacks" "$d/LICENSES"
  cp -c -R "$REAL_APP" "$d/Horizon.app" 2>/dev/null || cp -R "$REAL_APP" "$d/Horizon.app"
  for t in $tag $BASE; do print '#!/bin/sh' > "$d/game/$t/horizon-client"; chmod +x "$d/game/$t/horizon-client"; done
  print x > "$d/game/$tag/.local/horizon-client/26.3/f"
  printf 'fov:70\nkey_key.jump:key.keyboard.space\nkey_key.sneak:key.keyboard.left.shift\nrenderDistance:6\n' > "$d/extras/settings/options.txt"
  print 'a:1' > "$d/extras/settings/horizon-mods.txt"; print '{}' > "$d/extras/settings/config/m.json"
  print 'pickedShaderPack:' > "$d/extras/horizon-graphics.txt"; print 'zoom=1' > "$d/extras/minimap/settings.ini"
  dd if=/dev/urandom of="$d/extras/resourcepacks/A.zip" bs=1m count=12 2>/dev/null
  dd if=/dev/urandom of="$d/extras/resourcepacks/B.zip" bs=1m count=12 2>/dev/null
  dd if=/dev/urandom of="$d/extras/shaderpacks/S.zip" bs=1m count=2 2>/dev/null; print 's=1' > "$d/extras/shaderpacks/S.zip.txt"
  print '["vanilla","file/A.zip","file/B.zip"]' > "$d/extras/pack-order.json"
  cp "$REPO/dist/extras/start.sh" "$REPO/dist/extras/play-offline.sh" "$d/extras/"
  sed -e "s/__TAG__/$tag/" -e "s/__BASE__/$BASE/" -e "s/__SHORT__/$short/" "$REPO/dist/install.command" > "$d/Install Horizon M1.command"
  cp "$REPO/dist/uninstall.command" "$d/Uninstall Horizon M1.command"
}
mkpkg $TAG1 daily7-fix8 "$ROOT/p1"
mkpkg $TAG2 daily7-fix9 "$ROOT/p2"
P1="$ROOT/p1/Horizon M1"; P2="$ROOT/p2/Horizon M1"

hl() { HOME="$H" HORIZON_LAUNCHER_HOME="$L" HORIZON_HOME="$G" "$APP/Contents/MacOS/horizon-launcher" "$@"; }
# A player who already uses Horizon: launcher app, an old build selected and pinned, a world, key binds, servers, an own pack.
mkplayer() {   # <name>  (sets H L G APP)
  local b="$ROOT/$1"
  H="$b/home"; L="$H/Library/Application Support/horizon-launcher"; G="$H/Library/Application Support/horizon"; APP="$b/Applications/Horizon.app"
  mkdir -p "$H/Applications" "$L/versions/old-build" "$G/saves/World1" "$G/resourcepacks" "${APP:h}"
  touch "$L/versions/old-build/.installed"
  cp -c -R "$REAL_APP" "$APP" 2>/dev/null || cp -R "$REAL_APP" "$APP"
  printf 'key_key.jump:key.keyboard.j\nfov:90\nresourcePacks:["vanilla","file/Mine.zip"]\n' > "$G/options.txt"
  print -n 'servers-dat-bytes' > "$G/servers.dat"; print x > "$G/saves/World1/level.dat"; print x > "$G/resourcepacks/Mine.zip"
  print 'name:Playerone' > "$G/horizon-player.txt"
  hl settings selected-version old-build >/dev/null; hl instance version horizon old-build >/dev/null
}
run_inst() {   # <pkg> [VAR=value...]: the installer in the throwaway home, offline player Tester1
  local pkg=$1; shift
  env HOME="$H" HORIZON_LAUNCHER_HOME="$L" HORIZON_HOME="$G" HM1_APP="$APP" HM1_TEST=1 HM1_LOOK=1 HM1_MODE=2 HM1_NAME=Tester1 "$@" \
    zsh "$pkg/Install Horizon M1.command" </dev/null >"$ROOT/last-install.log" 2>&1
}
run_uninst() {   # <pkg> <answers...>: one answer per prompt
  local pkg=$1; shift
  print -l -- "$@" | env HOME="$H" HORIZON_LAUNCHER_HOME="$L" HORIZON_HOME="$G" HM1_APP="$APP" HM1_TEST=1 HM1_TRASH_DIR="$ROOT/trash" \
    zsh "$pkg/Uninstall Horizon M1.command" >"$ROOT/last-uninstall.log" 2>&1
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

# =============================== A: instance mode, a player who already has Horizon
mkplayer A
cp -R "$G" "$ROOT/A.G.before"; ldir_state "$ROOT/A.L.before"; hl settings > "$ROOT/A.settings.before"; inst_block horizon > "$ROOT/A.horizon.before"
LIB0=$(kb "$H/Library")
run_inst "$P1" HM1_PROFILE=instance; rc=$?
[[ $rc -eq 0 ]] || { print "--- installer log"; tail -15 "$ROOT/last-install.log"; }
check "A install in instance mode exits 0" test $rc -eq 0
IH="$G/instances/horizon-m1"
check "A default instance byte-identical (diff -r, instances/ aside)" diff -r -x instances "$ROOT/A.G.before" "$G"
check "A launcher global settings unchanged" test "$(hl settings)" = "$(cat $ROOT/A.settings.before)"
check "A default instance's version pin unchanged" test "$(inst_block horizon)" = "$(cat $ROOT/A.horizon.before)"
check "A instance Horizon M1 pinned to the build" test "$(inst_pin horizon-m1)" = "$TAG1"
check "A instance has tuned settings, packs, shader, mod config" test -f "$IH/options.txt" -a -f "$IH/horizon-graphics.txt" -a -f "$IH/resourcepacks/A.zip" -a -f "$IH/shaderpacks/S.zip" -a -f "$IH/config/m.json"
check "A player's key bind carried over, author's other keys and settings kept" test "$(grep -c '^key_key.jump:key.keyboard.j$' "$IH/options.txt")" = 1 -a "$(grep -c '^key_key.sneak:' "$IH/options.txt")" = 1 -a "$(grep -c '^fov:70$' "$IH/options.txt")" = 1
check "A player's own pack list not copied, M1 packs enabled" test "$(grep -c 'Mine.zip' "$IH/options.txt")" = 0 -a "$(grep -c 'file/A.zip' "$IH/options.txt")" = 1
check "A servers.dat copied" cmp -s "$G/servers.dat" "$IH/servers.dat"
check "A profile.txt = instance; helper scripts installed" test "$(cat "$L/horizon-m1/profile.txt")" = instance -a -x "$L/horizon-m1/start.sh" -a -x "$L/horizon-m1/play-offline.sh"
check "A start.sh starts it with play --instance, play-offline.sh uses the instance folder" test "$(grep -c 'play --instance' "$L/horizon-m1/start.sh")" -ge 1 -a "$(grep -c 'instances/\$(cat' "$L/horizon-m1/play-offline.sh")" = 1
info "A launcher shows these instances (instance list --json): $(hl instance --json list | grep '"name"' | tr -d ' \n')"
info "A disk added to ~/Library by the install: $(( $(kb "$H/Library") - LIB0 )) KB (du; the build in versions/ is shared, not duplicated)"

cp -R "$G" "$ROOT/A.G.i1"; ldir_state "$ROOT/A.L.i1"
run_inst "$P1" HM1_PROFILE=instance; rc=$?; ldir_state "$ROOT/A.L.i2"
check "A re-install exits 0" test $rc -eq 0
check "A re-install idempotent: game folder identical" diff -r "$ROOT/A.G.i1" "$G"
check "A re-install idempotent: launcher folder identical" same_ldir "$ROOT/A.L.i1" "$ROOT/A.L.i2"
run_inst "$P1"
check "A re-install without HM1_PROFILE keeps instance mode" test "$(cat "$L/horizon-m1/profile.txt")" = instance
run_inst "$P2"; rc=$?
check "A update to the next build: exits 0, instance moves to it" test $rc -eq 0 -a "$(inst_pin horizon-m1)" = "$TAG2"
check "A update: default instance, its pin and the launcher settings untouched" test "$(diff -r -x instances "$ROOT/A.G.before" "$G")" = "" -a "$(hl settings)" = "$(cat $ROOT/A.settings.before)" -a "$(inst_block horizon)" = "$(cat $ROOT/A.horizon.before)"
check "A update: new build installed, previous kept as fallback, player's own build kept" test -d "$L/versions/$TAG2" -a -d "$L/versions/$TAG1" -a -d "$L/versions/old-build"
run_uninst "$P2" y
check "A uninstall (no worlds): instance gone from disk and from the launcher" test ! -e "$IH" -a "$(hl instance --json list | grep -c '"id"')" = 1
check "A uninstall: default instance byte-identical, no instances/ left" test "$(diff -r "$ROOT/A.G.before" "$G")" = ""
check "A uninstall: launcher settings and horizon pin as before" test "$(hl settings)" = "$(cat $ROOT/A.settings.before)" -a "$(inst_block horizon)" = "$(cat $ROOT/A.horizon.before)"
ldir_state "$ROOT/A.L.end"
check "A uninstall restores the before-state of the launcher folder" same_ldir "$ROOT/A.L.before" "$ROOT/A.L.end"
check "A uninstall: Horizon M1.app gone, no DELETE question asked" test ! -e "$H/Applications/Horizon M1.app" -a "$(grep -c DELETE "$ROOT/last-uninstall.log")" = 0

# worlds in the instance: Return keeps everything, DELETE removes
for ans in "" DELETE; do
  mkplayer W$ans; run_inst "$P1" HM1_PROFILE=instance
  mkdir -p "$G/instances/horizon-m1/saves/Mine1"; print x > "$G/instances/horizon-m1/saves/Mine1/level.dat"
  run_uninst "$P1" y "$ans"
  if [[ -z "$ans" ]]; then
    check "W uninstall with a world, Return: instance and world kept, pin back to latest" test -f "$G/instances/horizon-m1/saves/Mine1/level.dat" -a -z "$(inst_pin horizon-m1)"
  else
    check "W uninstall with a world, DELETE: instance goes to the Trash" test ! -e "$G/instances/horizon-m1" -a -d "$ROOT/trash"
  fi
done

# =============================== B: default mode (the old behaviour), same player
mkplayer B
cp -R "$G" "$ROOT/B.G.before"; ldir_state "$ROOT/B.L.before"; hl settings > "$ROOT/B.settings.before"; LIB0=$(kb "$H/Library")
run_inst "$P1" HM1_PROFILE=default; rc=$?
check "B install in default mode exits 0" test $rc -eq 0
info "B default-instance entries changed by the install: $(diff -rq "$ROOT/B.G.before" "$G" | wc -l | tr -d ' ') (options.txt edited, packs, shader, config added)"
info "B launcher global setting lines changed: $(diff "$ROOT/B.settings.before" <(hl settings) | grep -c '^[<>]')"
info "B disk added to ~/Library by the install: $(( $(kb "$H/Library") - LIB0 )) KB"
run_uninst "$P1" y y
info "B uninstall: default-instance entries still differing from before: $(diff -rq "$ROOT/B.G.before" "$G" | wc -l | tr -d ' '); launcher settings restored: $([[ "$(hl settings)" == "$(cat $ROOT/B.settings.before)" ]] && print yes || print no)"

# =============================== C: an install from before profile.txt stays in default mode until asked
mkplayer C; hl settings > "$ROOT/C.settings.before"
run_inst "$P1" HM1_PROFILE=default; rm -f "$L/horizon-m1/profile.txt" "$L/horizon-m1/instance.txt"   # what an old installer left
run_inst "$P2"
check "C old install keeps default mode on update" test "$(cat "$L/horizon-m1/profile.txt")" = default -a ! -e "$G/instances"
run_inst "$P2" HM1_PROFILE=instance
check "C HM1_PROFILE=instance moves it to its own instance" test "$(cat "$L/horizon-m1/profile.txt")" = instance -a "$(inst_pin horizon-m1)" = "$TAG2"
run_inst "$P2" HM1_PROFILE=default
check "C going back to default without uninstalling is refused" test "$(cat "$L/horizon-m1/profile.txt")" = instance
run_uninst "$P2" y y
check "C uninstall after the move restores the launcher's global settings" test "$(hl settings)" = "$(cat $ROOT/C.settings.before)" -a ! -e "$G/instances/horizon-m1"

# =============================== D: a Mac with no Horizon at all
H="$ROOT/D/home"; L="$H/Library/Application Support/horizon-launcher"; G="$H/Library/Application Support/horizon"; APP="$ROOT/D/Applications/Horizon.app"
mkdir -p "$H" "${APP:h}"
run_inst "$P1"; rc=$?
check "D fresh Mac: installs in instance mode" test $rc -eq 0 -a "$(cat "$L/horizon-m1/profile.txt")" = instance -a -f "$G/instances/horizon-m1/options.txt"
check "D fresh Mac: nothing in the game folder but instances/" test "$(find "$G" -mindepth 1 -maxdepth 1 ! -name instances | wc -l | tr -d ' ')" = 0
run_uninst "$P1" y
check "D fresh Mac: uninstall leaves no game folder, launcher folder or app" test ! -e "$G" -a ! -e "$L" -a ! -e "$APP"

print ""
if (( FAILS )); then print "RESULT: $FAILS FAIL"; exit 1; else print "RESULT: PASS (all checks)"; fi
