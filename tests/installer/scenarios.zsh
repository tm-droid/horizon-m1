# Installer, updater and uninstaller scenarios a) to i) (sourced by run.zsh after lib.zsh and the release fixtures).
# Each sc_* function builds its own throwaway Mac under $ROOT, runs the real scripts from the repo against it and
# asserts the file tree and the launcher state (settings, instances). Nothing here starts the game.

# ----- helpers
all() { local c; for c; do eval "$c" || return 1; done; }   # check "desc" all 'cmd1' 'cmd2': every command must succeed
mkzip() { ditto -c -k --keepParent "$1/Horizon M1" "$2"; }
run_sh() {   # [VAR=value...]: install.sh (the one-line installer) in the throwaway home
  renv
  env "${RENV[@]}" $RUN_ANS "$@" zsh "$REPO/install.sh" </dev/null >"$ROOT/last-sh.log" 2>&1
}
untouched() { [[ ! -e "$L" && ! -e "$G" && ! -e "$APP" && ! -e "$H/Applications" ]]; }
m1files() { (cd "$L/horizon-m1" 2>/dev/null && find . -type f | sed 's|^\./||' | sort | tr '\n' ' '); }
logged() { grep -q -- "$1" "${2:-$ROOT/last-install.log}"; }
mkshim() {   # <name> <script body>: a stand-in for a command, in its own folder $SHIMDIR/<name>.d (put it on EXTRA_PATH)
  mkdir -p "$SHIMDIR/$1.d"; print -r -- "#!/bin/zsh
$2" > "$SHIMDIR/$1.d/$1"; chmod +x "$SHIMDIR/$1.d/$1"
}
# A stub of the running game and launcher: processes whose command lines the pgrep shim recognises. (A copied
# /bin/sleep is killed by macOS, and the live game may be running, so the real pgrep is never asked.)
SP="$ROOT/stubproc"
mkstubprocs() {
  mkdir -p "$SP/MacOS"
  for f in horizon-client MacOS/horizon-launcher; do
    print -r -- '#!/bin/zsh
zmodload zsh/zselect; zselect -t $(( ${1:-120} * 100 ))' > "$SP/$f"; chmod +x "$SP/$f"
  done
  mkshim pgrep 'P="$HM1_STUBPROC"
case "$*" in
  "-qx horizon-client") ps -axo pid=,command= | awk -v p="$P/horizon-client" '"'"'$3==p {f=1} END {exit !f}'"'"' ;;
  "-lf MacOS/horizon-launcher") ps -axo pid=,command= | awk -v p="$P/MacOS/horizon-launcher" '"'"'$3==p {print; f=1} END {exit !f}'"'"' ;;
  *) exec /usr/bin/pgrep "$@" ;;
esac'
}
# ditto stops (after copying) when its target ends with $HM1_SHIM_HANG: the install is "interrupted" mid-copy.
mkhang() {
  mkshim ditto 'for a; do last=$a; done
/usr/bin/ditto "$@" || exit $?
if [[ -n "${HM1_SHIM_HANG:-}" && "$last" == *"$HM1_SHIM_HANG" ]]; then print $$ > "$HM1_SHIM_MARK"; sleep 120; fi'
}
HANG_MARK="$ROOT/hang.mark"
hang_wait() { local i; for i in {1..150}; do [[ -s "$HANG_MARK" ]] && return 0; sleep 0.2; done; return 1; }
kill_hung() {   # SIGKILL the installer that waits in the ditto shim (no trap runs: a crash or power loss), then the shim
  local sp ip; sp=$(<"$HANG_MARK"); ip=$(ps -o ppid= -p "$sp" | tr -d ' ')
  kill -9 "$ip" 2>/dev/null; pkill -P "$sp" 2>/dev/null; kill "$sp" 2>/dev/null; wait 2>/dev/null; rm -f "$HANG_MARK"
}
count_partial() { find "$L" \( -name '*.partial' -o -name '*.new' -o -name '*.old' \) 2>/dev/null | wc -l | tr -d ' '; }
no_play() { [[ ! -f "$HM1_STUB_LOG" ]] || ! grep -q '^play' "$HM1_STUB_LOG"; }   # the stub launcher records every call; the real one is only exec'd for list/settings/instance
# The real launcher writes settings.json in full once a setting changed, so the file may differ after a restore while
# `hl settings` (compared separately) is identical.
same_ldir_nosettings() { diff <(grep -v ' ./settings.json$' "$1.files") <(grep -v ' ./settings.json$' "$2.files") >/dev/null && diff "$1.dirs" "$2.dirs" >/dev/null; }
settings_line() { hl settings | sed -n "s/^$1: //p"; }

# ----- a) clean Mac, install.sh with a local zip (install.sh -> install.command), both profiles
sc_a() {
  local prof rc
  for prof in instance default; do
    mkclean a-$prof
    run_sh HM1_ZIP="$Z1" HM1_PROFILE=$prof; rc=$?
    [[ $rc -eq 0 ]] || tail -15 "$ROOT/last-sh.log"
    check "a/$prof: install.sh exits 0 and unzips, runs the installer" all 'test $rc -eq 0' 'logged '\''Unzipping'\'' "$ROOT/last-sh.log"'
    check "a/$prof: launcher app installed and runs" test -x "$APP/Contents/MacOS/horizon-launcher" -a "$(hl --version 2>&1 | wc -l | tr -d ' ')" = 1
    check "a/$prof: base release and build installed, marked complete, no leftovers" test -f "$L/versions/$BASE/.installed" -a -f "$L/versions/$TAG1/.installed" -a "$(count_partial)" = 0
    check "a/$prof: answers saved (version, profile, look, mode, player)" test "$(cat "$L/horizon-m1/version.txt")" = "$TAG1" -a "$(cat "$L/horizon-m1/profile.txt")" = $prof -a "$(cat "$L/horizon-m1/look.txt")" = full -a "$(cat "$L/horizon-m1/mode.txt")" = offline -a "$(cat "$L/horizon-m1/player.txt")" = Tester1
    check "a/$prof: before.txt says the Mac had nothing" test "$(grep -c '^known=1$' "$L/horizon-m1/before.txt")" = 1 -a "$(grep -c '^app=0$' "$L/horizon-m1/before.txt")" = 1 -a "$(grep -c '^gdir=0$' "$L/horizon-m1/before.txt")" = 1
    check "a/$prof: Horizon M1 app in ~/Applications, helper scripts executable" test -d "$H/Applications/Horizon M1.app" -a -x "$L/horizon-m1/start.sh" -a -x "$L/horizon-m1/play-offline.sh"
    check "a/$prof: install.sh's temporary folder removed" test -z "$(command ls "$ROOT/tmp")"
    check "a/$prof: the game was never started (no play call)" no_play
    if [[ $prof == instance ]]; then
      check "a/instance: instance Horizon M1 pinned to the build, default instance unpinned" test "$(inst_pin horizon-m1)" = "$TAG1" -a -z "$(inst_pin horizon)"
      check "a/instance: launcher global settings file not created" test ! -e "$L/settings.json" -a -f "$L/instances.json"
      check "a/instance: game folder holds only instances/, with tuned settings, packs, shader, config" test "$(find "$G" -mindepth 1 -maxdepth 1 | wc -l | tr -d ' ')" = 1 -a -f "$G/instances/horizon-m1/options.txt" -a -f "$G/instances/horizon-m1/horizon-graphics.txt" -a -f "$G/instances/horizon-m1/resourcepacks/A.zip" -a -f "$G/instances/horizon-m1/shaderpacks/S.zip" -a -f "$G/instances/horizon-m1/config/m.json"
      check "a/instance: helper folder content" test "$(m1files)" = "added-inst.sha added-inst.txt before.txt install.lock instance.txt look.txt mode.txt play-offline.sh player.txt profile.txt start.sh version.txt versions.txt "
    else
      check "a/default: build selected, auto-install and pruning off" test "$(settings_line selected_version)" = "\"$TAG1\"" -a "$(settings_line install_new_versions)" = false -a "$(settings_line prune_old_versions)" = false
      check "a/default: Horizon's own instance pinned to the build and selected, settings.json written" test "$(inst_pin horizon)" = "$TAG1" -a -f "$L/settings.json" -a -f "$L/instances.json"
      check "a/default: tuned settings, packs, shader, config in the game folder, no instances/" test -f "$G/options.txt" -a -f "$G/horizon-graphics.txt" -a -f "$G/resourcepacks/A.zip" -a -f "$G/shaderpacks/S.zip" -a -f "$G/config/m.json" -a ! -e "$G/instances"
      check "a/default: helper folder content" test "$(m1files)" = "added.sha added.txt before.txt install.lock look.txt mode.txt play-offline.sh player.txt profile.txt settings-changed start.sh version.txt versions.txt "
    fi
  done
}

# ----- b) bad SHA-256 refuses, nothing written (through install.sh's download path, from a file:// "release")
sc_b() {
  local rel="$ROOT/rel" sha rc size
  mkdir -p "$rel"; cp "$Z1" "$rel/Horizon-M1.zip"
  sha=$(shasum -a 256 "$Z1" | awk '{print $1}'); size=$(stat -f %z "$Z1")
  print "{\"tag\": \"$TAG1\", \"sha256\": \"$(printf "%064d" 0)\", \"size\": $size}" > "$rel/horizon-m1.json"
  mkclean b1; run_sh HM1_RELEASE_BASE="file://$rel"; rc=$?
  check "b1 wrong checksum: install.sh refuses with the checksum message" all 'test $rc -ne 0' 'logged '\''checksum mismatch'\'' "$ROOT/last-sh.log"'
  check "b1 wrong checksum: nothing written (no launcher folder, app, game folder, ~/Applications), temp folder gone" untouched
  check "b1 wrong checksum: temp folder removed" test -z "$(command ls "$ROOT/tmp")"
  print "{\"tag\": \"$TAG1\", \"size\": $size}" > "$rel/horizon-m1.json"
  mkclean b2; run_sh HM1_RELEASE_BASE="file://$rel"; rc=$?
  check "b2 no checksum available: refuses, nothing written" all 'test $rc -ne 0 -a "$(grep -c '\''Could not get the checksum'\'' "$ROOT/last-sh.log")" = 1' 'untouched'
  print "{\"tag\": \"$TAG1\", \"sha256\": \"$sha\", \"size\": $size}" > "$rel/horizon-m1.json"
  mkclean b3; run_sh HM1_RELEASE_BASE="file://$rel"; rc=$?
  [[ $rc -eq 0 ]] || tail -8 "$ROOT/last-sh.log"
  check "b3 control, right checksum: 'Checksum OK' and the install completes" all 'test $rc -eq 0' 'logged '\''Checksum OK'\'' "$ROOT/last-sh.log"' 'test -f "$L/versions/$TAG1/.installed"'
  # A failed manifest download once ended install.sh silently, before its GitHub API fallback and its message.
  mkshim curl 'exit 7'; mkclean b4; EXTRA_PATH="$SHIMDIR/curl.d"; run_sh; rc=$?; EXTRA_PATH=
  check "b4 no network: says it could not reach GitHub, nothing written" all 'test $rc -ne 0' 'logged '\''Could not reach GitHub'\'' "$ROOT/last-sh.log"' 'untouched'
  mkshim curl 'case "$*" in *api.github.com*) print "not json"; exit 0;; esac; exit 7'; mkclean b5; EXTRA_PATH="$SHIMDIR/curl.d"; run_sh; rc=$?; EXTRA_PATH=
  check "b5 unreadable API answer: says how to download by hand, nothing written" all 'test $rc -ne 0' 'logged '\''Download it by hand'\'' "$ROOT/last-sh.log"' 'untouched'
}

# ----- c) low disk refuses before writing
sc_c() {
  local rc
  mkshim df 'print "Filesystem 1024-blocks Used Available Capacity Mounted on"; print "/dev/x 100 99 1024 99% /"'
  mkclean c1; EXTRA_PATH="$SHIMDIR/df.d"; run_sh HM1_ZIP="$Z1"; rc=$?; EXTRA_PATH=
  check "c1 install.sh on a nearly full disk: refuses with the 3 GB message" all 'test $rc -ne 0' 'logged '\''3 GB of free disk'\'' "$ROOT/last-sh.log"'
  check "c1 install.sh low disk: nothing written" untouched
  mkclean c2; run_inst "$P1" HM1_ZIP_KB=99999999999999; rc=$?
  check "c2 installer, release larger than the free space: refuses with the disk message" all 'test $rc -ne 0' 'logged '\''Not enough free disk space'\'''
  check "c2 installer low disk: nothing written (no launcher folder, no lock, no before.txt, no app)" untouched
  mkclean c3; run_inst "$P1"; rc=$?
  check "c3 control, enough space: installs" test $rc -eq 0 -a -f "$L/versions/$TAG1/.installed"
}

# ----- d) game or launcher running: wait, then refuse; HM1_WAIT_PID and a quitting game: proceed
sc_d() {
  local rc t0 dt sp
  mkstubprocs; EXTRA_PATH="$SHIMDIR/pgrep.d"
  mkclean d1; zsh "$SP/horizon-client" 120 & sp=$!
  run_inst "$P1" HM1_TEST_PROCS=1 HM1_STUBPROC="$SP" HM1_WAIT_SECS=2; rc=$?; kill $sp 2>/dev/null; wait 2>/dev/null
  check "d1 game running: waits, then refuses (Quit the game first)" all 'test $rc -ne 0' 'logged '\''Waiting for Horizon to quit'\''' 'logged '\''Horizon is running'\'''
  check "d1 game running: nothing written" untouched
  mkclean d2; zsh "$SP/MacOS/horizon-launcher" 120 & sp=$!
  run_inst "$P1" HM1_TEST_PROCS=1 HM1_STUBPROC="$SP" HM1_WAIT_SECS=2; rc=$?; kill $sp 2>/dev/null; wait 2>/dev/null
  check "d2 launcher open: waits, then refuses (Quit it first)" all 'test $rc -ne 0' 'logged '\''launcher is open'\'''
  check "d2 launcher open: nothing written" untouched
  mkclean d3; zsh "$SP/horizon-client" 3 & sp=$!; t0=$SECONDS
  run_inst "$P1" HM1_TEST_PROCS=1 HM1_STUBPROC="$SP" HM1_WAIT_SECS=30; rc=$?; dt=$(( SECONDS - t0 )); wait 2>/dev/null
  check "d3 game quits after 3 s: the installer waited for it and went on" all 'test $rc -eq 0 -a $dt -ge 2 -a $dt -lt 25' 'logged '\''Waiting for Horizon to quit'\''' 'test -f "$L/versions/$TAG1/.installed"'
  mkclean d4; sleep 3 & sp=$!; t0=$SECONDS
  run_inst "$P1" HM1_TEST_PROCS=1 HM1_STUBPROC="$SP" HM1_WAIT_SECS=30 HM1_WAIT_PID=$sp; rc=$?; dt=$(( SECONDS - t0 )); wait 2>/dev/null
  check "d4 HM1_WAIT_PID of a process that exits in 3 s: waited for it, then proceeded" test $rc -eq 0 -a $dt -ge 2 -a $dt -lt 25 -a -f "$L/versions/$TAG1/.installed"
  EXTRA_PATH=
}

# ----- e) interrupted install (killed mid-copy, no trap runs), then re-run
sc_e() {
  local rc v0
  mkhang
  mkclean e1; EXTRA_PATH="$SHIMDIR/ditto.d"; rm -f "$HANG_MARK"
  run_inst_bg "$P1" HM1_PROFILE=instance HM1_SHIM_HANG="$TAG1.partial" HM1_SHIM_MARK="$HANG_MARK"
  hang_wait || bad "e1 the installer never reached the build copy"
  check "e1 killed mid-copy: a .partial folder is left, the build is not marked installed" test -d "$L/versions/$TAG1.partial" -a ! -e "$L/versions/$TAG1"
  kill_hung; EXTRA_PATH=
  run_inst "$P1" HM1_PROFILE=instance; rc=$?
  check "e1 re-run completes" test $rc -eq 0 -a -f "$L/versions/$TAG1/.installed" -a -f "$L/versions/$BASE/.installed"
  check "e1 re-run: no .partial, .new or .old left; instance pinned to the build" test "$(count_partial)" = 0 -a "$(inst_pin horizon-m1)" = "$TAG1" -a "$(cat "$L/horizon-m1/version.txt")" = "$TAG1"
  check "e1 re-run: versions.txt lists each build once" test "$(sort "$L/horizon-m1/versions.txt" | uniq -d | wc -l | tr -d ' ')" = 0
  # the launcher app swap: an older launcher is installed; the copy of the new one is killed
  mkclean e2; appcopy "$APP"; setappver "$APP" 0.0.1; EXTRA_PATH="$SHIMDIR/ditto.d"; rm -f "$HANG_MARK"
  run_inst_bg "$P1" HM1_SHIM_HANG="Horizon.app.new" HM1_SHIM_MARK="$HANG_MARK"
  hang_wait || bad "e2 the installer never reached the launcher copy"
  kill_hung; EXTRA_PATH=
  check "e2 killed during the launcher copy: the old launcher is intact and runs" all 'test "$(appver "$APP")" = 0.0.1 -a -x "$APP/Contents/MacOS/horizon-launcher"' 'hl settings >/dev/null'
  run_inst "$P1"; rc=$?
  check "e2 re-run: new launcher in place, no Horizon.app.new or .old left" test $rc -eq 0 -a "$(appver "$APP")" = "$(appver "$P1/Horizon.app")" -a ! -e "$APP.new" -a ! -e "$APP.old"
  # a crash between the two renames of the swap: only Horizon.app.old exists
  mkclean e3; appcopy "$APP"; setappver "$APP" 0.0.1; mv "$APP" "$APP.old"
  run_inst "$P1"; rc=$?
  check "e3 only Horizon.app.old on disk (crash between the renames): re-run recovers, new launcher in place, no .old" test $rc -eq 0 -a -x "$APP/Contents/MacOS/horizon-launcher" -a "$(appver "$APP")" = "$(appver "$P1/Horizon.app")" -a ! -e "$APP.old"
}

# ----- f) a second install while one runs refuses on the lock
sc_f() {
  local rc
  mkhang; mkclean f; EXTRA_PATH="$SHIMDIR/ditto.d"; rm -f "$HANG_MARK"
  run_inst_bg "$P1" HM1_SHIM_HANG="$TAG1.partial" HM1_SHIM_MARK="$HANG_MARK"
  hang_wait || bad "f the first installer never reached the build copy"
  ldir_state "$ROOT/f.before"; EXTRA_PATH=
  run_inst "$P1"; rc=$?
  ldir_state "$ROOT/f.after"
  check "f second install refuses: 'Another Horizon M1 install or update is running'" all 'test $rc -ne 0' 'logged '\''Another Horizon M1 install or update is running'\'''
  check "f second install changed nothing in the launcher folder (the first one's partial copy is untouched)" same_ldir "$ROOT/f.before" "$ROOT/f.after"
  check "f the second run did not clear the first one's .partial" test -d "$L/versions/$TAG1.partial"
  kill_hung
  run_inst "$P1"; rc=$?
  check "f after the first one died the lock is free: a third install completes" test $rc -eq 0 -a -f "$L/versions/$TAG1/.installed" -a "$(count_partial)" = 0
}

# ----- g) update from an older release to a newer one through start.sh's update prompt (osascript and open stubbed)
sc_g() {
  local rc IH dead man
  mkplayer g; IH="$G/instances/horizon-m1"; man="$ROOT/g-manifest.json"
  hl settings > "$ROOT/g.settings.before"; cp -R "$G" "$ROOT/g.G.before"
  run_inst "$P1" HM1_PROFILE=instance; rc=$?
  check "g first install (older release) exits 0, instance pinned to it" test $rc -eq 0 -a "$(inst_pin horizon-m1)" = "$TAG1"
  # the player plays: turns pack B off, changes a setting, builds a world
  sed -i '' -e 's|,"file/B.zip"||' -e 's|^fov:.*|fov:99|' "$IH/options.txt"
  mkdir -p "$IH/saves/Mine1"; print mine > "$IH/saves/Mine1/level.dat"
  cp "$IH/options.txt" "$ROOT/g.opts.player"; cp "$IH/servers.dat" "$ROOT/g.servers.before" 2>/dev/null
  # start.sh: a newer build is in the manifest; the dialog answer is "Update"
  print "{\"tag\": \"$TAG2\", \"short\": \"daily7-fix9\"}" > "$man"
  mkshim osascript 'if [[ "$*" == *"-l JavaScript"* ]]; then exec /usr/bin/osascript "$@"; fi
print -r -- "dialog $*" >> "$HM1_SHIM_LOG"; print Update'
  EXTRA_PATH="$SHIMDIR/osascript.d"; renv; : > "$ROOT/shim.log"
  env "${RENV[@]}" HM1_MANIFEST_URL="file://$man" zsh "$L/horizon-m1/start.sh" </dev/null >"$ROOT/last-start.log" 2>&1; rc=$?; EXTRA_PATH=
  check "g start.sh offers the update, 'Update' writes update.command, opens it and exits without starting the game" all 'test $rc -eq 0 -a -x "$L/horizon-m1/update.command"' 'grep -q '\''HM1_WAIT_PID='\'' "$L/horizon-m1/update.command"' 'grep -q '\''HM1_START=1'\'' "$L/horizon-m1/update.command"' 'grep -q '\''open .*update.command'\'' "$ROOT/shim.log"' 'no_play'
  # update.command would curl install.sh; the same install.sh runs here on the newer zip, waiting for a start.sh that is gone
  sleep 0 & dead=$!; wait $dead
  RUN_ANS=(); run_sh HM1_ZIP="$Z2" HM1_WAIT_PID=$dead; rc=$?; RUN_ANS=(HM1_LOOK=1 HM1_MODE=2 HM1_NAME=Tester1)
  [[ $rc -eq 0 ]] || tail -10 "$ROOT/last-sh.log"
  check "g update keeps the saved answers and exits 0 ('Updating from ...')" all 'test $rc -eq 0' 'logged '\''Updating from'\'' "$ROOT/last-sh.log"'
  check "g update: new build pinned and recorded, previous build kept as fallback, base and the player's own build kept" test "$(inst_pin horizon-m1)" = "$TAG2" -a "$(cat "$L/horizon-m1/version.txt")" = "$TAG2" -a -d "$L/versions/$TAG2" -a -d "$L/versions/$TAG1" -a -d "$L/versions/$BASE" -a -d "$L/versions/old-build"
  check "g update: the player's options (fov, pack B left off) and world are untouched [A10]" test "$(grep -c '^fov:99$' "$IH/options.txt")" = 1 -a "$(grep -c 'file/B.zip' "$IH/options.txt")" = 0 -a "$(cat "$IH/saves/Mine1/level.dat")" = mine
  check "g update: the player's options.txt is byte-identical" cmp -s "$IH/options.txt" "$ROOT/g.opts.player"
  check "g update: default instance and launcher global settings untouched" test "$(diff -r -x instances "$ROOT/g.G.before" "$G")" = "" -a "$(hl settings)" = "$(cat "$ROOT/g.settings.before")"
  # a third release: the oldest M1 build goes, the one it replaces stays
  sleep 0 & dead=$!; wait $dead
  RUN_ANS=(); run_sh HM1_ZIP="$Z3" HM1_WAIT_PID=$dead; rc=$?; RUN_ANS=(HM1_LOOK=1 HM1_MODE=2 HM1_NAME=Tester1)
  check "g second update: pinned to the newest, previous kept, the build before it pruned, base and own build kept" test $rc -eq 0 -a "$(inst_pin horizon-m1)" = "$TAG3" -a -d "$L/versions/$TAG3" -a -d "$L/versions/$TAG2" -a ! -e "$L/versions/$TAG1" -a -d "$L/versions/$BASE" -a -d "$L/versions/old-build"
  check "g second update: player's files still untouched, no leftovers" all 'cmp -s "$IH/options.txt" "$ROOT/g.opts.player"' 'test "$(cat "$IH/saves/Mine1/level.dat")" = mine -a "$(count_partial)" = 0'
}

# ----- h) uninstall after the player edited an installer-added file and added a world
sc_h() {
  local IH
  # default profile: edited file and the world stay, the rest the installer added goes, launcher setup is restored
  mkplayer h1; cp -R "$G" "$ROOT/h1.G.before"; ldir_state "$ROOT/h1.L.before"; hl settings > "$ROOT/h1.settings.before"
  run_inst "$P1" HM1_PROFILE=default
  print 'a:edited by the player' > "$G/horizon-mods.txt"; mkdir -p "$G/saves/NewWorld"; print w > "$G/saves/NewWorld/level.dat"
  sed -i '' 's|^fov:.*|fov:99|' "$G/options.txt"
  run_uninst "$P1" y y
  check "h1 default: the edited mods file, the edited options and both worlds are kept" test "$(cat "$G/horizon-mods.txt")" = "a:edited by the player" -a "$(grep -c '^fov:99$' "$G/options.txt")" = 1 -a -f "$G/saves/NewWorld/level.dat" -a -f "$G/saves/World1/level.dat"
  check "h1 default: unchanged installer-added packs, shader and config are removed" test ! -e "$G/resourcepacks/A.zip" -a ! -e "$G/resourcepacks/B.zip" -a ! -e "$G/shaderpacks/S.zip" -a ! -e "$G/config/m.json"
  check "h1 default: the player's own pack and servers.dat are kept" test -f "$G/resourcepacks/Mine.zip" -a "$(cat "$G/servers.dat")" = servers-dat-bytes
  check "h1 default: M1 app, helper folder and the installed builds gone; the player's own build and launcher stay" test ! -e "$H/Applications/Horizon M1.app" -a ! -e "$L/horizon-m1" -a ! -e "$L/versions/$TAG1" -a ! -e "$L/versions/$BASE" -a -d "$L/versions/old-build" -a -x "$APP/Contents/MacOS/horizon-launcher"
  check "h1 default: launcher settings and the Horizon pin are back as before" test "$(hl settings)" = "$(cat "$ROOT/h1.settings.before")" -a "$(inst_pin horizon)" = old-build
  ldir_state "$ROOT/h1.L.end"
  check "h1 default: launcher folder is the before-state again (settings.json aside, compared above)" same_ldir_nosettings "$ROOT/h1.L.before" "$ROOT/h1.L.end"
  # instance profile: the instance (edited options, a world) is kept; the pin goes back to latest; the rest goes
  mkplayer h2; cp -R "$G" "$ROOT/h2.G.before"; ldir_state "$ROOT/h2.L.before"; hl settings > "$ROOT/h2.settings.before"; IH="$G/instances/horizon-m1"
  run_inst "$P1" HM1_PROFILE=instance
  sed -i '' 's|^fov:.*|fov:99|' "$IH/options.txt"; mkdir -p "$IH/saves/Mine1"; print w > "$IH/saves/Mine1/level.dat"
  run_uninst "$P1" y ""
  check "h2 instance: the instance with the edited options and the world is kept, pinned to latest again" test "$(grep -c '^fov:99$' "$IH/options.txt")" = 1 -a -f "$IH/saves/Mine1/level.dat" -a -z "$(inst_pin horizon-m1)"
  check "h2 instance: M1 app, helper folder, installed builds gone; default instance and launcher settings as before" test ! -e "$H/Applications/Horizon M1.app" -a ! -e "$L/horizon-m1" -a ! -e "$L/versions/$TAG1" -a "$(diff -r -x instances "$ROOT/h2.G.before" "$G")" = "" -a "$(hl settings)" = "$(cat "$ROOT/h2.settings.before")" -a "$(inst_pin horizon)" = old-build
}

# ----- i) offline prepare with no Minecraft on the Mac: a clean failure, no Mojang download
sc_i() {
  local rc
  mkclean i; mkdir -p "$H/Library/Application Support/fakemc/assets" "$H/Library/Application Support/fakemc/versions/26.3"
  mkshim curl 'print -r -- "curl $*" >> "$HM1_SHIM_LOG"; exit 7'
  EXTRA_PATH="$SHIMDIR/curl.d"; : > "$ROOT/shim.log"
  run_inst "$PN" HM1_PROFILE=instance; rc=$?
  check "i prepare without Minecraft: exits non-zero with the 'could not find Minecraft Java 26.3' menu" all 'test $rc -ne 0' 'logged '\''Horizon could not find Minecraft Java 26.3'\''' 'logged '\''download it from Mojang'\'''
  check "i an other launcher's folder was tried and its failure reported" all "logged 'Found Minecraft 26.3 in'" "logged 'That folder did not work'" 'test -s "$L/horizon-m1/prepare.log"'
  check "i no network: curl never ran, no Minecraft folder was made, the build is not marked prepared" test ! -s "$ROOT/shim.log" -a ! -e "$L/minecraft" -a ! -d "$L/versions/$TAGN/.local/horizon-client/26.3"
  check "i the game was never started" no_play
  # A29: quitting at the prompt must not turn the next run into a silent 'update' that skips the questions
  RUN_ANS=(); run_inst "$PN" HM1_PROFILE=instance; rc=$?; RUN_ANS=(HM1_LOOK=1 HM1_MODE=2 HM1_NAME=Tester1)
  check "i re-run after quitting at the prompt asks its questions again (not 'Updating ... Keeping your choices') [A29]" test "$(grep -c 'Keeping your choices' "$ROOT/last-install.log")" = 0
  EXTRA_PATH=
}

# ----- j) first offline install with Minecraft on the Mac: the launcher prepares the base release, and the build must
# get those files too, or play-offline.sh cannot start it (daily7-fix5 had this fault)
sc_j() {
  local rc
  mkclean j; export HM1_STUB_MC=$BASE
  run_inst "$PN" HM1_PROFILE=instance; rc=$?
  unset HM1_STUB_MC
  check "j install exits 0 and says Done" all 'test $rc -eq 0' "logged 'Done.'"
  check "j the build itself has the game files" test -d "$L/versions/$TAGN/.local/horizon-client/26.3"
}

# ----- optional: the published latest-release manifest is readable (needs the network: HM1_TEST_NET=1)
sc_net() {
  local json out
  json=$(curl -fsSL --max-time 20 "https://github.com/tm-droid/horizon-m1/releases/latest/download/horizon-m1.json") || { bad "net latest-release manifest not reachable"; return; }
  out=$(/usr/bin/osascript -l JavaScript -e 'function run(a) { const m = JSON.parse(a[0]); return m.tag + " " + m.sha256.length; }' "$json")
  check "net the latest release's manifest has a build tag and a 64-character sha256" test "${out##* }" = 64 -a "${out%% *}" = "${out%% *}" -a -n "${out%% *}"
}
