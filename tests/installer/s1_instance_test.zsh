#!/bin/zsh
# Installer profile test (also run by run.zsh): "Horizon M1" in its own launcher instance (HM1_PROFILE=instance) versus the player's
# default instance (HM1_PROFILE=default). Runs only in throwaway folders under /private/tmp, with the real launcher
# binary (read and exec only; the stub launcher when it is missing) and a fake build; never starts the game. Usage: tests/installer/s1_instance_test.zsh
# Prints PASS/FAIL per check and INFO rows for the comparison. Exit 1 on any FAIL.
# A fake release folder stands in for dist/package.sh's zip: package.sh reads the live launcher folder and copies
# about 1 GB, and the structural test needs only the same layout.
set -u
REPO="${HM1_REPO:-${0:A:h:h:h}}"
ROOT="${HM1_TEST_ROOT:-/private/tmp/claude-503/s1/inst-test}"
source "$REPO/tests/installer/lib.zsh"   # fixtures shared with run.zsh: mkpkg, mkplayer, run_inst, run_uninst, hl, ...
setup_root
mkpkg $TAG1 daily7-fix8 "$ROOT/p1"
mkpkg $TAG2 daily7-fix9 "$ROOT/p2"
P1="$ROOT/p1/Horizon M1"; P2="$ROOT/p2/Horizon M1"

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
mkclean D
run_inst "$P1"; rc=$?
check "D fresh Mac: installs in instance mode" test $rc -eq 0 -a "$(cat "$L/horizon-m1/profile.txt")" = instance -a -f "$G/instances/horizon-m1/options.txt"
check "D fresh Mac: nothing in the game folder but instances/" test "$(find "$G" -mindepth 1 -maxdepth 1 ! -name instances | wc -l | tr -d ' ')" = 0
run_uninst "$P1" y
check "D fresh Mac: uninstall leaves no game folder, launcher folder or app" test ! -e "$G" -a ! -e "$L" -a ! -e "$APP"

print ""
if (( FAILS )); then print "RESULT: $FAILS FAIL"; exit 1; else print "RESULT: PASS (all checks)"; fi
