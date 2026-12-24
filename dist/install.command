#!/bin/zsh
# Horizon M1 installer. Double-click it (first time: right-click > Open, see the README).
# Installs the Horizon launcher and the M1-tuned Horizon build, then sets up either a
# Microsoft account (normal) or an offline player (no sign-in). Running it again updates: it keeps the
# answers given last time (HM1_ASK=1 asks again). HM1_START=1 starts the game at the end.
# New installs play in their own launcher instance, "Horizon M1" (own worlds, options, packs and mods; the
# default Horizon instance and the launcher's global settings stay as they are). An install made before that
# keeps playing in the default instance until it is run again with HM1_PROFILE=instance. HM1_TEST=1 (tests):
# no running-game check (unless HM1_TEST_PROCS=1), no opening apps. HM1_WAIT_SECS: how long to wait for Horizon to quit (30).
set -eu

HERE="${0:A:h}"
TAG="__TAG__"
SHORT="__SHORT__"                # TAG without the commit and hash: what players see (daily7-fix3)
BASE="__BASE__"                  # the Horizon release the M1 build is patched on; prepare needs it
# HM1_APP / HM1_CLI / HORIZON_LAUNCHER_HOME / HORIZON_HOME point the installer at other places (for tests).
LDIR="${HORIZON_LAUNCHER_HOME:-$HOME/Library/Application Support/horizon-launcher}"
GDIR="${HORIZON_HOME:-$HOME/Library/Application Support/horizon}"
APP="${HM1_APP:-/Applications/Horizon.app}"
CLI="${HM1_CLI:-$APP/Contents/MacOS/horizon-launcher}"
M1DIR="$LDIR/horizon-m1"
INSTNAME="Horizon M1"

say() { print -P "%B==>%b $*"; }
HELP="Need help? Message whoever sent you Horizon, or open an issue: https://github.com/tm-droid/horizon-m1/issues"
die() { print -P "%F{red}%BError:%b%f $*" >&2; print "$HELP"; print "Press Return to close."; read -r _; exit 1; }
ask() { print -n "$1 "; read -r REPLY || { print "\nInput closed."; exit 1; }; }

clear 2>/dev/null || true
print -P "%BHorizon M1 installer%b  (build $SHORT)\n"

[[ "$(uname -m)" == arm64 ]] || die "This build is for Apple Silicon Macs (M1/M2/M3/M4) only."
[[ -d "$HERE/Horizon.app" && -d "$HERE/game/$TAG" && -d "$HERE/game/$BASE" ]] || die "Run this from inside the unzipped \"Horizon M1\" folder."
game_up() { [[ -z "${HM1_TEST:-}" || -n "${HM1_TEST_PROCS:-}" ]] && pgrep -qx horizon-client; }
# Any launcher process whatever its arguments: an open window keeps its settings in memory and writes them
# back later, undoing the version picked below. Not `horizon-launcher mcp`, the server agents use: it keeps none.
launcher_up() { [[ -z "${HM1_TEST:-}" || -n "${HM1_TEST_PROCS:-}" ]] && pgrep -lf 'MacOS/horizon-launcher' | grep -qv 'horizon-launcher mcp$'; }
launch() { [[ -n "${HM1_TEST:-}" ]] || open "$@"; }
# An update started from the Horizon M1 app may begin while the app, launcher or game is still quitting:
# wait up to 30 s (for the app's process first, when it passed HM1_WAIT_PID), then refuse.
if [[ -n "${HM1_WAIT_PID:-}" ]]; then
  for i in {1..$(( ${HM1_WAIT_SECS:-30} * 2 ))}; do kill -0 "$HM1_WAIT_PID" 2>/dev/null || break; sleep 0.5; done
fi
for i in {1..$(( ${HM1_WAIT_SECS:-30} * 2 ))}; do
  game_up || launcher_up || break
  (( i == 1 )) && say "Waiting for Horizon to quit"
  sleep 0.5
done
game_up && die "Horizon is running. Quit the game first."
launcher_up && die "The Horizon launcher is open. Quit it (Cmd+Q) first."

# Free KiB where $1 lives, counting APFS purgeable space (df does not); falls back to df.
free_kb() {
  local b; b=$(/usr/bin/osascript -l JavaScript -e 'ObjC.import("Foundation");
    function run(a){const k="NSURLVolumeAvailableCapacityForImportantUsageKey";
    const d=$.NSURL.fileURLWithPath(a[0]).resourceValuesForKeysError($([k]),null);
    return d.isNil()?"":String(ObjC.unwrap(d.objectForKey(k)))}' "$1" 2>/dev/null)
  if [[ "$b" == <-> ]]; then print $(( b / 1024 )); else df -k "$1" | awk 'NR==2 {print $4}'; fi
}
# Needs the zip (HM1_ZIP_KB, set by install.sh), twice the unzipped size, 1 GB margin and $1 KiB extra.
need_disk() {
  local ext need free
  ext=$(du -sk "$HERE" | awk '{print $1}')
  need=$(( ${HM1_ZIP_KB:-0} + 2 * ext + 1024 * 1024 + ${1:-0} ))
  free=$(free_kb "$HOME")
  (( free >= need )) || die "Not enough free disk space: about $(( need / 1048576 + 1 )) GB needed, $(( free / 1048576 )) GB free. Free some up, then run this again."
}

need_disk 0   # before anything is written: a refusal leaves no trace

# Restores the old launcher app if this run stops between the two renames of the swap, and drops leftovers.
SWAP_OLD=
cleanup() {
  local rc=$?
  [[ -n "$SWAP_OLD" && -d "$SWAP_OLD" && ! -e "$APP" ]] && mv "$SWAP_OLD" "$APP"
  rm -rf "$APP.new"
  return $rc
}
trap cleanup EXIT
trap 'exit 130' INT; trap 'exit 143' TERM; trap 'exit 129' HUP

# One installer at a time (two would race on versions.txt, added.txt and the .partial folders). The kernel
# drops the lock when this script ends, however it ends. The fd stays open for the whole run.
[[ -e "$LDIR" ]] && LDIR_HAD=1 || LDIR_HAD=0   # before.txt records whether the launcher folder existed before us
mkdir -p "$M1DIR"
zmodload zsh/system
: >> "$M1DIR/install.lock"
zsystem flock -t 0 -f LOCKFD "$M1DIR/install.lock" || die "Another Horizon M1 install or update is running. Wait for it to finish, then run this again."

# The launcher's instances as "<id of the one Play starts> <version Horizon's own instance is pinned to, or ->".
instances() {
  local f rc
  f=$(mktemp) || return 1
  "$CLI" instance --json list >"$f" 2>/dev/null || { rm -f "$f"; return 1; }
  /usr/bin/osascript -l JavaScript - "$f" <<'JS'
ObjC.import('Foundation');
function run(argv) {
  const l = JSON.parse($.NSString.stringWithContentsOfFileEncodingError(argv[0], $.NSUTF8StringEncoding, null).js);
  const sel = l.find(i => i.selected), h = l.find(i => i.id == 'horizon');
  return (sel ? sel.id : '-') + ' ' + (h && h.version ? h.version : '-');
}
JS
  rc=$?; rm -f "$f"; return $rc
}

# Instance mode: the look step below rewrites options.txt and horizon-graphics.txt, files this installer added. Their
# note is renewed when the player had not changed them, so the uninstaller still sees them as unchanged.
sha_of() { shasum -a 256 < "$1" | awk '{print $1}'; }
noted_sha() { sed -n "s/^\\([0-9a-f]*\\)  $1\$/\\1/p" "$M1DIR/$ADDLOG.sha" 2>/dev/null | tail -1; }

# One field ($2: id, name, home or version; empty when none) of the launcher instance whose id or name is $1.
inst_field() {
  local f out
  f=$(mktemp) || return 1
  "$CLI" instance --json list >"$f" 2>/dev/null || { rm -f "$f"; return 1; }
  out=$(/usr/bin/osascript -l JavaScript - "$f" "$1" "$2" <<'JS'
ObjC.import('Foundation');
function run(argv) {
  const l = JSON.parse($.NSString.stringWithContentsOfFileEncodingError(argv[0], $.NSUTF8StringEncoding, null).js);
  const q = argv[1].toLowerCase(), i = l.find(i => i.id == argv[1]) || l.find(i => i.name.toLowerCase() == q);
  return i && i[argv[2]] ? String(i[argv[2]]) : '';
}
JS
  ); rm -f "$f"; print -r -- "$out"
}

# Copies $1 to $WORK/$2 (the game folder, or the instance's folder in instance mode) only if the player has no
# such file, and notes it in $ADDLOG.txt for the uninstaller. cp -c clones on APFS: no second copy on disk.
WORK=$GDIR; ADDLOG=added
add_file() {
  [[ -e "$WORK/$2" ]] && return 0
  mkdir -p "$WORK/${2:h}" && { cp -c "$1" "$WORK/$2" 2>/dev/null || cp "$1" "$WORK/$2"; } || return 1
  print -r -- "$2" >> "$M1DIR/$ADDLOG.txt"
  # "<sha256>  <path>": the uninstaller trashes a file only while it still has this hash (the player edits settings).
  print -r -- "$(shasum -a 256 < "$WORK/$2" | awk '{print $1}')  $2" >> "$M1DIR/$ADDLOG.sha"
}

# Answers from the last run. An update with all of them asks nothing.
PREV=$(cat "$M1DIR/version.txt" 2>/dev/null || true)
SAVED_LOOK=$(cat "$M1DIR/look.txt" 2>/dev/null || true)
# look.txt is full or plain. Builds up to daily7-fix3 saved 1 (full), 2 (fast, now the same as full) or 3 (plain).
case "$SAVED_LOOK" in full|1|2) SAVED_LOOK=1 ;; plain|3) SAVED_LOOK=2 ;; *) SAVED_LOOK= ;; esac
SAVED_MODE=$(cat "$M1DIR/mode.txt" 2>/dev/null || true)
SAVED_NAME=$(cat "$M1DIR/player.txt" 2>/dev/null || true)
# Where the build is installed: instance (own launcher instance) or default (the player's Horizon instance, with
# the launcher's global settings switched to the M1 build, as installs up to daily7-fix5 did). An install that
# predates profile.txt keeps playing in the default instance; HM1_PROFILE=instance moves it.
SAVED_PROFILE=$(cat "$M1DIR/profile.txt" 2>/dev/null || true)
if [[ -n "${HM1_PROFILE:-}" ]]; then PROFILE=$HM1_PROFILE
elif [[ -n "$SAVED_PROFILE" ]]; then PROFILE=$SAVED_PROFILE
elif [[ -n "$PREV" ]]; then PROFILE=default
else PROFILE=instance; fi
[[ "$PROFILE" == (instance|default) ]] || die "HM1_PROFILE must be instance or default."
[[ "$SAVED_PROFILE" == instance && "$PROFILE" == default ]] && die "This Horizon M1 plays in its own instance. To go back to the default instance, run the uninstaller first."
UPDATE=0
# incomplete: an earlier run stopped before it finished (the player quit at the Minecraft prompt): ask again.
if [[ -z "${HM1_ASK:-}" && ! -e "$M1DIR/incomplete" && -n "$SAVED_LOOK" && ( "$SAVED_MODE" == microsoft || ( "$SAVED_MODE" == offline && -n "$SAVED_NAME" ) ) ]]; then
  UPDATE=1
  : ${HM1_LOOK:=$SAVED_LOOK}
  [[ "$SAVED_MODE" == offline ]] && { : ${HM1_MODE:=2}; : ${HM1_NAME:=$SAVED_NAME}; } || : ${HM1_MODE:=1}
  WHO="Microsoft account"; [[ "$HM1_MODE" == 2 ]] && WHO="offline as ${HM1_NAME:-}"
  LOOKNAME=full; [[ "$HM1_LOOK" == 2 ]] && LOOKNAME=plain
  print "Updating${PREV:+ from ${${PREV##*-m1-}%-*}}. Keeping your choices: $LOOKNAME look, $WHO."
  print "(To change them, run the installer with HM1_ASK=1.)\n"
fi
: > "$M1DIR/incomplete"   # removed when the install is complete

# What the player had before Horizon M1, written once by the first install (updates keep it), so the
# uninstaller removes only what Horizon M1 added and gives back the player's own launcher setup.
# An install by an older installer has no record: known=0, and the uninstaller asks.
if [[ ! -e "$M1DIR/before.txt" ]]; then
  if [[ -n "$PREV" ]]; then
    B="known=0"
  else
    have() { [[ -e "$1" ]] && print 1 || print 0; }
    B="known=1
app=$(have "$APP")
ldir=$LDIR_HAD
gdir=$(have "$GDIR")
minecraft=$(have "$LDIR/minecraft")
shader=$(sed -n 's/^pickedShaderPack://p' "$GDIR/horizon-graphics.txt" 2>/dev/null | head -1)
versions=$(find "$LDIR/versions" -mindepth 1 -maxdepth 1 -type d ! -name '*.partial' -exec basename {} \; 2>/dev/null | tr '\n' ' ')"
    if [[ -x "$CLI" ]]; then
      SET=$("$CLI" settings 2>/dev/null || true)
      INST=$(instances || print '- -')
      B+="
selected=$(print -r -- "$SET" | sed -n 's/^selected_version: "\(.*\)"$/\1/p')
install_new=$(print -r -- "$SET" | sed -n 's/^install_new_versions: //p')
prune=$(print -r -- "$SET" | sed -n 's/^prune_old_versions: //p')
instance=${INST% *}
pin=${INST#* }"
    fi
  fi
  mkdir -p "$M1DIR"
  print -r -- "$B" > "$M1DIR/before.txt"
fi
mkdir -p "$M1DIR"
# The versions this installer put in (the uninstaller removes only these). An older install noted none:
# its current build is surely ours.
[[ -e "$M1DIR/versions.txt" || -z "$PREV" ]] || print -r -- "$PREV" > "$M1DIR/versions.txt"

say "Clearing the download quarantine on this folder"
xattr -dr com.apple.quarantine "$HERE" 2>/dev/null || true

# 1. Launcher app. Copied next to the target first, then swapped in by two renames (the old one is the backup
#    until the new one is in place), so a failed copy never leaves /Applications without a working launcher.
#    `mv new Horizon.app` onto an existing folder would nest it, hence the rename of the old one first.
install_app() {
  local new="$APP.new" old="$APP.old"
  [[ -d "$old" && ! -e "$APP" ]] && mv "$old" "$APP"   # an earlier run stopped between the two renames
  rm -rf "$new" "$old"
  ditto "$HERE/Horizon.app" "$new" || { rm -rf "$new"; return 1; }
  [[ -x "$new/Contents/MacOS/horizon-launcher" ]] || { rm -rf "$new"; return 1; }
  if [[ -e "$APP" ]]; then
    SWAP_OLD=$old
    mv "$APP" "$old" || { SWAP_OLD=; rm -rf "$new"; return 1; }
  fi
  if ! mv "$new" "$APP"; then
    [[ -n "$SWAP_OLD" ]] && mv "$old" "$APP"
    SWAP_OLD=; rm -rf "$new"; return 1
  fi
  rm -rf "$old"; SWAP_OLD=
}
# The app counts as installed only when its program is there (a half-copied folder is replaced).
if [[ -x "$CLI" ]]; then
  OLD=$(defaults read "$APP/Contents/Info.plist" CFBundleShortVersionString 2>/dev/null || echo 0)
  NEW=$(defaults read "$HERE/Horizon.app/Contents/Info.plist" CFBundleShortVersionString) || die "The Horizon launcher in this folder is damaged. Download Horizon M1 again."
  if [[ "$(printf '%s\n%s\n' "$OLD" "$NEW" | sort -V | tail -1)" == "$OLD" ]]; then
    say "Horizon launcher $OLD is already installed (keeping it)"
  else
    say "Updating the Horizon launcher $OLD -> $NEW"
    install_app || die "Could not update ${APP:h}/Horizon.app (the old one is untouched). Drag Horizon.app there by hand, then run this again."
  fi
else
  say "Installing the Horizon launcher to ${APP:h}"
  install_app || die "Could not copy to ${APP:h}. Drag Horizon.app there by hand, then run this again."
fi
xattr -dr com.apple.quarantine "$APP" 2>/dev/null || true

# 2. The base release and the tuned build on top of it
mkdir -p "$LDIR/versions"
for t in "$BASE" "$TAG"; do
  if [[ -d "$LDIR/versions/$t" ]]; then
    say "$t is already installed (keeping its prepared game files)"
  else
    say "Installing $t"
    rm -rf "$LDIR/versions/$t.partial"
    ditto "$HERE/game/$t" "$LDIR/versions/$t.partial" || { rm -rf "$LDIR/versions/$t.partial"; die "Could not copy $t (disk full?)."; }
    mv "$LDIR/versions/$t.partial" "$LDIR/versions/$t" || die "Could not install $t."
    print -r -- "$t" >> "$M1DIR/versions.txt"
  fi
  # The launcher's own "installed completely" marker: it lists only versions that have it.
  : > "$LDIR/versions/$t/.installed"
done
# An update reuses the game files an older build already prepared, when both builds use the same
# preparer: the launcher's `versions` command copies them in. Then no Minecraft install is needed again.
PREPARED="$LDIR/versions/$TAG/.local/horizon-client/26.3/horizon-resources.json"
if [[ ! -e "$PREPARED" ]]; then
  "$CLI" versions >/dev/null 2>&1 || true
  [[ -e "$PREPARED" ]] && say "Reused the game files your previous Horizon build prepared"
fi

# 3. Make Play start it.
NEWINST=0
if [[ "$PROFILE" == instance ]]; then
  # Its own launcher instance: its own worlds, options, packs and mods in instances/<id>/ of the game folder, pinned
  # to this build. The launcher's global settings (selected version, auto-install, pruning) and the player's default
  # Horizon instance are not touched: pruning keeps every build an instance is pinned to. Never `instance select`
  # (that is global); the Horizon M1 app starts it with `play --instance`.
  "$CLI" instance --help >/dev/null 2>&1 || die "The Horizon launcher on this Mac has no instances. Update it, then run this again."
  INSTID=$(cat "$M1DIR/instance.txt" 2>/dev/null || true)
  if [[ -n "$INSTID" && -z "$(inst_field "$INSTID" id)" ]]; then   # the player deleted it in the launcher
    INSTID=; rm -f "$M1DIR/instance.txt" "$M1DIR/added-inst.txt" "$M1DIR/added-inst.sha"
  fi
  if [[ -z "$INSTID" ]]; then
    INSTID=$(inst_field "$INSTNAME" id)
    if [[ -n "$INSTID" ]]; then
      # The player already has an instance of that name: use it, and the uninstaller will not delete it.
      grep -q '^m1instance=' "$M1DIR/before.txt" 2>/dev/null || print "m1instance=1" >> "$M1DIR/before.txt"
    else
      "$CLI" instance create "$INSTNAME" >/dev/null || die "The launcher could not make the $INSTNAME instance."
      INSTID=$(inst_field "$INSTNAME" id); NEWINST=1
    fi
    [[ -n "$INSTID" ]] || die "The launcher does not list the $INSTNAME instance."
    print -r -- "$INSTID" > "$M1DIR/instance.txt"
  fi
  # An install that played in the default instance before leaves its launcher-wide settings for the uninstaller to restore.
  [[ -z "$SAVED_PROFILE" && -n "$PREV" ]] && : > "$M1DIR/settings-changed"
  "$CLI" instance version "$INSTID" "$TAG" >/dev/null || die "The launcher refused to pin $INSTNAME to the build."
  [[ "$(inst_field "$INSTID" version)" == "$TAG" ]] || die "The launcher does not pin $INSTNAME to $SHORT."
  WORK=$(inst_field "$INSTID" home); ADDLOG=added-inst
  [[ -n "$WORK" ]] || die "The launcher reports no folder for $INSTNAME."
  say "Pinned the $INSTNAME instance to $TAG (your default Horizon instance and the launcher's settings are untouched)"
else
  : > "$M1DIR/settings-changed"
  "$CLI" settings selected-version "$TAG" >/dev/null || die "The launcher refused the build. Send the text above to whoever gave you this."
  "$CLI" settings install-new-versions off >/dev/null || die "The launcher refused the install-new-versions setting."
  "$CLI" settings prune-old-versions off >/dev/null || die "The launcher refused the prune-old-versions setting."
  # Play starts the selected instance's pinned version before the launcher's selection, so pin Horizon's own
  # instance to this build and make Play start it. A pin from before (or another selected instance) would
  # otherwise keep playing another version.
  "$CLI" instance version horizon "$TAG" >/dev/null || die "The launcher refused to pin Horizon to the build."
  "$CLI" instance select horizon >/dev/null || die "The launcher refused to select the Horizon instance."
  PLAYS=$(instances || true)
  [[ "$PLAYS" == "horizon $TAG" ]] || die "The launcher does not play $SHORT after setup (it reports: ${PLAYS:-nothing})."
  say "Selected $TAG in the launcher"
fi
# Old M1 builds this installer put in take about 1 GB each. Keep this one, its base release and the one it
# replaces (a fallback: Settings > selected version in the launcher). Never a build the player made.
typeset -U KEEP; KEEP=()
for t in ${(f)"$(cat "$M1DIR/versions.txt" 2>/dev/null || true)"}; do
  if [[ "$t" == *-m1-* && "$t" != "$TAG" && "$t" != "$BASE" && "$t" != "$PREV" && -d "$LDIR/versions/$t" ]]; then
    rm -rf "$LDIR/versions/$t" && say "Removed the old build ${${t##*-m1-}%-*}"
  fi
  if [[ -d "$LDIR/versions/$t" ]]; then KEEP+=("$t"); fi
done
print -rl -- $KEEP > "$M1DIR/versions.txt"

# 4. The author's settings tuned for an 8 GB M1: video, controls, mod keys and mod configs, in $WORK (the
#    instance's folder, or the game folder in default mode). Each file is added only if it is not there yet,
#    so the player's own settings are never replaced.
mkdir -p "$WORK/config"
if (( NEWINST )); then
  # The launcher copied the default instance's options.txt into the new instance. Start from the author's instead,
  # with the player's own key binds, and copy the player's server list.
  rm -f "$WORK/options.txt"
  SEED=$(mktemp)
  if [[ -f "$GDIR/options.txt" ]] && grep -q '^key_' "$GDIR/options.txt"; then
    awk -F: 'NR==FNR { if ($1 ~ /^key_/) k[$1]=$0; next } ($1 in k) { print k[$1]; delete k[$1]; next } { print } END { for (x in k) print k[x] }' \
      "$GDIR/options.txt" "$HERE/extras/settings/options.txt" > "$SEED"
  else
    cp "$HERE/extras/settings/options.txt" "$SEED"
  fi
  add_file "$SEED" options.txt; rm -f "$SEED"
  [[ -f "$GDIR/servers.dat" ]] && add_file "$GDIR/servers.dat" servers.dat
fi
if [[ ! -e "$WORK/horizon-graphics.txt" ]]; then
  add_file "$HERE/extras/horizon-graphics.txt" horizon-graphics.txt
  say "Added M1 graphics settings"
fi
for f in options.txt horizon-mods.txt; do
  add_file "$HERE/extras/settings/$f" "$f"
done
(cd "$HERE/extras/settings/config" && find . -type f ! -name .DS_Store) | while IFS= read -r f; do
  add_file "$HERE/extras/settings/config/${f#./}" "config/${f#./}" || true
done
# A small minimap (64 instead of the mod's default 128), only if there are no minimap settings yet.
add_file "$HERE/extras/minimap/settings.ini" horizon-mods/.horizon-mod-data/minimap_worldmap_waypoints_reworked/settings.ini

# 5. The Horizon M1 app's script (update check, then start) and the offline helper, always installed so
#    the player can switch later.
for f in start.sh play-offline.sh; do
  cp "$HERE/extras/$f" "$M1DIR/$f" && chmod +x "$M1DIR/$f" || die "Could not copy $f."
done
print "$TAG" > "$M1DIR/version.txt"
print "$PROFILE" > "$M1DIR/profile.txt"
rm -f "$M1DIR/skipped.txt" "$M1DIR/update.command"

# "Horizon M1" in Launchpad (~/Applications), for both Microsoft and offline players. Replaces the older
# "Horizon Offline" app.
make_app() {
  OAPP="$HOME/Applications/Horizon M1.app"
  mkdir -p "$HOME/Applications"; rm -rf "$OAPP" "$HOME/Applications/Horizon Offline.app"
  osacompile -o "$OAPP" -e "do shell script quoted form of \"$M1DIR/start.sh\"" 2>/dev/null \
    || die "Could not make the Horizon M1 app."
  cp "$APP/Contents/Resources/horizon.icns" "$OAPP/Contents/Resources/applet.icns" 2>/dev/null || true
  touch "$OAPP"
}

# 6. The full look: resource packs + shader. Never overwrites pack files; keeps the player's own packs enabled.
print ""
print -P "%BInstall the full look (66 resource packs + MakeUp M1 shader)?%b"
print "  1) Full look   all packs + shader (recommended, about 60 fps on an M1 Air)"
print "  2) Plain       no packs, no shader (fastest)"
REPLY="${HM1_LOOK:-}"
[[ -n "$REPLY" ]] || ask "Type 1 or 2 and press Return [1]:"
[[ -z "$REPLY" ]] && REPLY=1
[[ "$REPLY" == 1 ]] || REPLY=2
if [[ "$REPLY" == 1 ]]; then print full; else print plain; fi > "$M1DIR/look.txt"
if [[ "$REPLY" == 1 ]]; then
  mkdir -p "$WORK/resourcepacks" "$WORK/shaderpacks"
  for f in "$HERE/extras/resourcepacks/"*.zip(N) "$HERE/extras/shaderpacks/"*(N.); do
    add_file "$f" "${f:h:t}/${f:t}" || true
  done
  SHADER=$(cd "$HERE/extras/shaderpacks" && command ls *.zip | head -1)
  # JavaScript for Automation, built into macOS. (/usr/bin/python3 is only a stub that pops up a
  # "install developer tools" dialog on Macs without the Xcode Command Line Tools.)
  OURS=()
  if [[ "$PROFILE" == instance ]]; then
    for f in options.txt horizon-graphics.txt; do
      [[ -f "$WORK/$f" && "$(noted_sha "$f")" == "$(sha_of "$WORK/$f")" ]] && OURS+=("$f")
    done
  fi
  # An update of a full look leaves the player's pack list and shader choice alone (they turn packs off); new
  # pack files are still added above, and the player enables them in the game.
  KEEPLOOK=0; [[ -n "$PREV" && "$SAVED_LOOK" == 1 && "$REPLY" == 1 ]] && KEEPLOOK=1
  /usr/bin/osascript -l JavaScript - "$HERE/extras/pack-order.json" "$WORK" "$SHADER" "$KEEPLOOK" <<'JS' >/dev/null || die "Could not write the game settings."
ObjC.import('Foundation');
function run(argv) {
  const [orderF, gd, shader, keep] = argv;
  const read = p => { const s = $.NSString.stringWithContentsOfFileEncodingError(p, $.NSUTF8StringEncoding, null); return s.isNil() ? null : s.js; };
  const write = (p, t) => { if (!$(t).writeToFileAtomicallyEncodingError(p, true, $.NSUTF8StringEncoding, null)) throw new Error('cannot write ' + p); };
  const full = JSON.parse(read(orderF));
  let packs = full;
  // Keep packs the player enabled themselves, on top (last wins). Optimized Bushy Leaves was part of the look up
  // to daily7-fix3 and is dropped (about 12 fps and 320 MB on an M1 Air).
  const opts = read(gd + '/options.txt');
  const line = opts === null ? undefined : opts.split(/\r?\n/).find(l => l.startsWith('resourcePacks:'));
  if (line) { try { packs = packs.concat(JSON.parse(line.slice(14)).filter(p => !full.includes(p) && !p.includes('Optimized Bushy Leaves'))); } catch (e) {} }
  const put = (path, key, value, extra) => {
    const t = read(path);
    const lines = t === null ? extra.slice() : t.split(/\r?\n/);
    if (t !== null && lines[lines.length - 1] === '') lines.pop();
    const i = lines.findIndex(l => l.startsWith(key + ':'));
    if (i >= 0) lines[i] = key + ':' + value; else lines.push(key + ':' + value);
    write(path, lines.join('\n') + '\n');
  };
  const graphics = read(gd + '/horizon-graphics.txt');
  const picked = graphics === null ? undefined : graphics.split(/\r?\n/).find(l => l.startsWith('pickedShaderPack:'));
  if (keep != '1' || !line) put(gd + '/options.txt', 'resourcePacks', JSON.stringify(packs), ['incompatibleResourcePacks:[]']);
  // MakeUp M1 replaces the MakeUp that releases up to daily7-fix5 picked: the same look, faster. Any other
  // shader, or none, is the player's choice and stays.
  const was = picked === undefined ? undefined : picked.slice(17).trim();
  const replaced = was === 'MakeUp-UltraFast-9.6.zip' && shader.startsWith('MakeUp-M1');
  if (keep != '1' || picked === undefined || replaced) put(gd + '/horizon-graphics.txt', 'pickedShaderPack', shader, []);
  return '';
}
JS
  for f in $OURS; do
    [[ "$(noted_sha "$f")" == "$(sha_of "$WORK/$f")" ]] || print -r -- "$(sha_of "$WORK/$f")  $f" >> "$M1DIR/$ADDLOG.sha"
  done
  say "Installed the look (resource packs + $SHADER)"
fi

print ""
print -P "%BHow will you play?%b"
print "  1) Microsoft account  (normal: multiplayer servers, your skin)"
print "  2) Offline            (no sign-in: singleplayer, LAN and offline-mode servers)"
REPLY="${HM1_MODE:-}"
[[ -n "$REPLY" ]] || ask "Type 1 or 2 and press Return:"
case "$REPLY" in
  2)
    NAME="${HM1_NAME:-}"
    while [[ ! "$NAME" =~ '^[A-Za-z0-9_]{3,16}$' ]]; do
      ask "Pick a player name (3-16 letters, numbers or _):"; NAME="$REPLY"
    done
    print "$NAME" > "$M1DIR/player.txt"
    print offline > "$M1DIR/mode.txt"

    # Any launcher folder on this Mac that holds Minecraft 26.3 (official launcher, Prism and its forks,
    # MultiMC, Modrinth App, ATLauncher, GDLauncher...), tried one by one.
    auto_prepare() {
      local d
      for d in "$HOME/Library/Application Support/"*(N/) "$HOME/.minecraft"(N/); do
        [[ "${d:t}" == horizon* ]] && continue
        [[ -d "$d/assets" || -d "$d/meta/assets" ]] || continue
        [[ -n "$(find "$d" -maxdepth 5 -type d -name 26.3 2>/dev/null | head -1)" ]] || continue
        print "   Found Minecraft 26.3 in ${d/#$HOME/~}, preparing from it (a few minutes)"
        "$CLI" prepare --minecraft "$d" --version "$TAG" >>"$M1DIR/prepare.log" 2>&1 && return 0
        print "   That folder did not work (details: ${M1DIR/#$HOME/~}/prepare.log)"
      done
      return 1
    }

    # Minecraft's own files from Mojang's public servers, no sign-in: the version JSON this build
    # pins (by its SHA-1), the client jar, the macOS libraries, the asset index and every asset,
    # each checked against the SHA-1 Mojang lists. They go where the launcher keeps its own
    # download ($LDIR/minecraft, the official launcher's layout), so `prepare` finds them there;
    # prepare fetches Java 25 and the server jar itself. Files already whole are kept, so a
    # stopped download goes on where it stopped. JSON is read with JavaScript for Automation:
    # macOS 12 has no jq.
    MOJANG_JS=$(cat <<'EOF'
ObjC.import('Foundation');
function run(a) {
  var d = JSON.parse($.NSString.stringWithContentsOfFileEncodingError(a[1], $.NSUTF8StringEncoding, null).js);
  var out = [], add = function (sha1, url, path) { out.push(sha1 + ' ' + url + ' ' + path); };
  if (a[0] == 'lock') return d.minecraft.version + ' ' + d.minecraft.manifest_sha1;
  if (a[0] == 'game') {
    var c = d.downloads.client, i = d.assetIndex;
    add(c.sha1, c.url, 'versions/' + d.id + '/' + d.id + '.jar');
    d.libraries.forEach(function (l) {
      var ok = !l.rules, x = l.downloads && l.downloads.artifact;
      (l.rules || []).forEach(function (r) { if (!r.os || r.os.name == 'osx') ok = r.action == 'allow'; });
      if (ok && x) add(x.sha1, x.url, 'libraries/' + x.path);
    });
    add(i.sha1, i.url, 'assets/indexes/' + i.id + '.json');
  } else {
    var seen = {};
    for (var k in d.objects) {
      var h = d.objects[k].hash;
      if (!seen[h]) { seen[h] = 1; add(h, 'https://resources.download.minecraft.net/' + h.slice(0, 2) + '/' + h, 'assets/objects/' + h.slice(0, 2) + '/' + h); }
    }
  }
  return out.join('\n');
}
EOF
)
    # One file: $1 SHA-1, $2 URL, $3 path (relative, no spaces). Kept when already whole.
    GET1='[[ -f $3 && "$(shasum -a 1 <$3)" == $1* ]] && exit 0
mkdir -p ${3:h} && curl -fsSL --retry 2 -o $3.partial $2 && [[ "$(shasum -a 1 <$3.partial)" == $1* ]] && mv $3.partial $3 && exit 0
rm -f $3.partial; print -u2 "   Failed: $2"; exit 1'
    mojang_json() { osascript -l JavaScript -e "$MOJANG_JS" "$@"; }
    mojang_get() { (cd "$LDIR/minecraft" && xargs -P 8 -n 3 /bin/zsh -c "$GET1" _); }
    mojang_download() {
      local pin v sha list
      pin=$(mojang_json lock "$LDIR/versions/$TAG/research-lock.json") || return 1
      v=${pin% *}; sha=${pin#* }
      mkdir -p "$LDIR/minecraft" || return 1
      (( $(free_kb "$LDIR/..") >= 600 * 1024 + 1024 * 1024 )) || { print "   Not enough free disk space for Minecraft (about 2 GB needed). Free some up, then type d again."; return 1; }
      print "   Downloading Minecraft $v from Mojang (about 560 MB)"
      print "$sha https://piston-meta.mojang.com/v1/packages/$sha/$v.json versions/$v/$v.json" | mojang_get || return 1
      list=$(mojang_json game "$LDIR/minecraft/versions/$v/$v.json") || return 1
      print "   The game and $(( ${#${(f)list}} - 2 )) libraries"
      print -r -- "$list" | mojang_get || return 1
      list=$(mojang_json objects "$LDIR/minecraft/${${(f)list}[-1]##* }") || return 1
      print "   Textures and sounds: ${#${(f)list}} files"
      print -r -- "$list" | mojang_get
    }

    say "Preparing the game's textures and sounds from your Minecraft: Java Edition install"
    print "   (needs Minecraft Java 26.3 installed and launched once, from the official launcher,"
    print "    Prism, Modrinth App, MultiMC, ATLauncher or GDLauncher)"
    until [[ -d "$LDIR/versions/$TAG/.local/horizon-client/26.3" ]] || "$CLI" prepare --version "$TAG" || auto_prepare; do
      print ""
      print "Horizon could not find Minecraft Java 26.3. Pick one:"
      print "  d       download it from Mojang (about 560 MB)"
      print "  Return  try again, after launching 26.3 once in your Minecraft launcher"
      print "  folder  drag your launcher's game folder (the one holding 'versions' and 'assets') into this window"
      ask "Type d, press Return, drag a folder, or type q to quit:"
      [[ "$REPLY" == q ]] && die "Not prepared. Run this installer again when Minecraft 26.3 is installed."
      if [[ "$REPLY" == d ]]; then
        ask "Do you have a Microsoft account that owns Minecraft: Java Edition? (y/n)"
        if [[ "$REPLY" == [yY]* ]]; then
          print "A browser page opens: type the code shown here and sign in."
          "$CLI" account sign-in && "$CLI" prepare --download --version "$TAG" || print "The download did not finish."
        else
          mojang_download || print "The download did not finish. Type d to go on where it stopped."
        fi
      elif [[ -n "$REPLY" ]]; then
        DIR="${${REPLY%% }//\\ / }"; DIR="${DIR//\'/}"
        "$CLI" settings minecraft-dir "$DIR" >/dev/null || print "That folder was refused."
      fi
    done
    # `prepare` fills the base release this build is patched on; `versions` then copies the files to the build,
    # as for an update above. Without that a first offline install could not start.
    [[ -d "$LDIR/versions/$TAG/.local/horizon-client/26.3" ]] || "$CLI" versions >>"$M1DIR/prepare.log" 2>&1 || true
    [[ -d "$LDIR/versions/$TAG/.local/horizon-client/26.3" ]] || die "The game files were prepared but did not reach this build (details: ${M1DIR/#$HOME/~}/prepare.log). Run this installer again."
    rm -f "$M1DIR/incomplete"

    say "Making the 'Horizon M1' app (you will find it in Launchpad)"
    make_app
    print ""
    print -P "%F{green}%BDone.%b%f Next time, open %BHorizon M1%b from Launchpad to play as $NAME"
    print "  (or Finder > Go > Home > Applications). It shows no window of its own: the game opens after a few seconds."
    print "  It checks for new Horizon M1 builds once a day and asks before updating."
    if [[ -n "${HM1_START:-}" || -n "${HM1_TEST:-}" ]]; then
      launch "$OAPP"
    else
      ask "Start it now? (y/n)"
      [[ "$REPLY" == [yY]* ]] && launch "$OAPP"
    fi
    ;;
  *)
    print microsoft > "$M1DIR/mode.txt"
    rm -f "$M1DIR/incomplete"
    say "Making the 'Horizon M1' app (you will find it in Launchpad)"
    make_app
    print ""
    if (( UPDATE )) && [[ "$PROFILE" == instance ]]; then
      print -P "%F{green}%BUpdated to $SHORT.%b%f Horizon M1 starts now. Next time, open it from Launchpad."
      launch "$OAPP"
      print "You can close this window."
      exit 0
    fi
    if (( UPDATE )); then
      print -P "%F{green}%BUpdated to $SHORT.%b%f The Horizon launcher opens now: press Play."
      print "  Next time, open Horizon M1 from Launchpad."
      launch "$APP"
      print "You can close this window."
      exit 0
    fi
    if [[ "$PROFILE" == instance ]]; then
      print -P "%F{green}%BDone.%b%f Horizon M1 has its own instance in the launcher; your Horizon instance is untouched."
      print "  The launcher opens now:"
      print "  1. Sign in with the Microsoft account that owns Minecraft: Java Edition."
      print "  2. Pick the $INSTNAME instance and press Play. The first start prepares the game (a few minutes)."
      print "  Next time, open Horizon M1 from Launchpad: it checks for updates, then starts the game."
      launch "$APP"
      print "You can close this window."
      exit 0
    fi
    print -P "%F{green}%BDone.%b%f Next time, open %BHorizon M1%b from Launchpad: it checks for updates, then opens"
    print "  the Horizon launcher. The launcher opens now:"
    print "  1. Sign in with the Microsoft account that owns Minecraft: Java Edition."
    print "  2. Press Play. The first start prepares the game (a few minutes), later ones are fast."
    print "  Do not press Install on a newer release unless you want to leave the M1 build."
    print "  Want more mods or packs? See \"Add your own mods and packs\" in the guide:"
    print "  https://github.com/tm-droid/horizon-m1#add-your-own-mods-and-packs"
    launch "$APP"
    ;;
esac
print "You can close this window."
