#!/bin/zsh
# Horizon M1 uninstaller. Double-click it (first time: right-click > Open).
# Moves to the Trash (nothing is deleted for good) only what the Horizon M1 installer added. If you had Horizon
# before, your launcher, its other versions and your settings stay, and Horizon M1's changes to the launcher
# are undone. Your worlds are kept unless you say otherwise.
set -eu

# HM1_APP / HM1_CLI / HORIZON_LAUNCHER_HOME / HORIZON_HOME point the uninstaller at other places (for tests);
# HM1_TEST=1 skips the running-game check and HM1_TRASH_DIR=<dir> moves things there instead of the Trash.
LDIR="${HORIZON_LAUNCHER_HOME:-$HOME/Library/Application Support/horizon-launcher}"
GDIR="${HORIZON_HOME:-$HOME/Library/Application Support/horizon}"
APP="${HM1_APP:-/Applications/Horizon.app}"
CLI="${HM1_CLI:-$APP/Contents/MacOS/horizon-launcher}"
M1DIR="$LDIR/horizon-m1"
ask() { print -n "$1 "; read -r REPLY || { print "\nInput closed."; exit 1; }; }
# macOS 15+ has /usr/bin/trash; older macOS asks Finder (it may ask once to allow Terminal to control Finder).
trash() {
  [[ -e "$1" ]] || return 0
  if [[ -n "${HM1_TRASH_DIR:-}" ]]; then mkdir -p "$HM1_TRASH_DIR" && mv "$1" "$HM1_TRASH_DIR/${1:t}.$RANDOM" || { print "  could not move to Trash: $1"; return 0; }
  elif [[ -x /usr/bin/trash ]]; then /usr/bin/trash "$1" || { print "  could not move to Trash: $1"; return 0; }
  else osascript -e "tell application \"Finder\" to delete (POSIX file \"$1\" as alias)" >/dev/null || { print "  could not move to Trash: $1"; return 0; }; fi
  print "  moved to Trash: $1"
}

clear 2>/dev/null || true
print -P "%BHorizon M1 uninstaller%b\n"
# Any launcher process but `horizon-launcher mcp` (the server agents use), whatever its arguments.
if [[ -z "${HM1_TEST:-}" ]] && { pgrep -qx horizon-client || pgrep -lf 'MacOS/horizon-launcher' | grep -qv 'horizon-launcher mcp$'; }; then
  print "Quit Horizon (the game and the launcher) first, then run this again."; ask "Press Return to close."; exit 1
fi
if [[ -e "$M1DIR/install.lock" ]]; then
  zmodload zsh/system
  zsystem flock -t 0 -f LOCKFD "$M1DIR/install.lock" || { print "A Horizon M1 install is running. Wait for it to finish, then run this again."; ask "Press Return to close."; exit 1; }
fi
if [[ ! -d "$M1DIR" && ! -d "$HOME/Applications/Horizon M1.app" && ! -d "$HOME/Applications/Horizon Offline.app" ]]; then
  print "Horizon M1 is not installed here. Nothing changed."; exit 0
fi

# What the installer noted: the player's setup before Horizon M1 (before.txt, key=value), the versions it put
# in (versions.txt, plus the current build in version.txt) and the game files it added (added.txt).
typeset -A B
if [[ -r "$M1DIR/before.txt" ]]; then
  while IFS='=' read -r k v; do [[ -z "$k" ]] || B[$k]="$v"; done < "$M1DIR/before.txt"
fi
typeset -U MINE
MINE=(${(f)"$(cat "$M1DIR/versions.txt" "$M1DIR/version.txt" 2>/dev/null || true)"})
HAD=(${=B[versions]:-})
MINE=(${MINE:|HAD})
typeset -U ADDED
ADDED=(${(f)"$(cat "$M1DIR/added.txt" 2>/dev/null || true)"})
# The installer noted a SHA-256 for every file it added ("<sha256>  <path>", added.sha). Only a file that still
# has it is ours to trash: the player edits settings files, and those stay. A file with no note (an older
# installer) goes only if it is a resource pack or shader, never a settings file.
typeset -A SUM
if [[ -r "$M1DIR/added.sha" ]]; then
  while IFS= read -r line; do [[ -z "$line" ]] || SUM[(e)${line#*  }]=${line%% *}; done < "$M1DIR/added.sha"
fi
TRASH=(); KEPT=()
for f in $ADDED; do
  [[ -f "$GDIR/$f" ]] || continue
  if [[ -n "${SUM[(e)$f]:-}" ]]; then
    [[ "$(shasum -a 256 < "$GDIR/$f" | awk '{print $1}')" == "${SUM[(e)$f]}" ]] && TRASH+=("$f") || KEPT+=("$f")
  elif [[ "$f" == (resourcepacks|shaderpacks)/* ]]; then TRASH+=("$f")
  else KEPT+=("$f")
  fi
done
# A copy: the helper folder may be in the Trash by the time it is read.
ADDF=$(mktemp); trap 'rm -f "$ADDF"' EXIT; print -rl -- $TRASH > "$ADDF"

# Where Horizon M1 was installed: its own launcher instance (instance.txt, files noted in added-inst.*), or the
# player's default instance (older installs: no profile.txt). The default instance is never deleted.
PROFILE=$(cat "$M1DIR/profile.txt" 2>/dev/null || true); [[ -n "$PROFILE" ]] || PROFILE=default
INSTID=; IHOME=; ITRASH=(); IKEPT=(); IWORLDS=0
if [[ "$PROFILE" == instance && -s "$M1DIR/instance.txt" ]]; then
  INSTID=$(cat "$M1DIR/instance.txt")
  IHOME="$GDIR/instances/$INSTID"
  typeset -A ISUM
  if [[ -r "$M1DIR/added-inst.sha" ]]; then
    while IFS= read -r line; do [[ -z "$line" ]] || ISUM[(e)${line#*  }]=${line%% *}; done < "$M1DIR/added-inst.sha"
  fi
  for f in ${(f)"$(cat "$M1DIR/added-inst.txt" 2>/dev/null || true)"}; do
    [[ -f "$IHOME/$f" ]] || continue
    [[ -n "${ISUM[(e)$f]:-}" && "$(shasum -a 256 < "$IHOME/$f" | awk '{print $1}')" == "${ISUM[(e)$f]}" ]] && ITRASH+=("$f") || IKEPT+=("$f")
  done
  [[ -d "$IHOME/saves" ]] && IWORLDS=$(find "$IHOME/saves" -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ')
fi

# ALL=1: the player had no Horizon before Horizon M1, so the launcher and its folder go too.
ALL=0
if [[ "${B[known]:-0}" == 1 ]]; then
  [[ "${B[app]:-1}" == 0 && "${B[ldir]:-1}" == 0 ]] && ALL=1
  GHAD=${B[gdir]:-1}
else
  print "This Horizon M1 was installed by an older installer, which kept no record of what you had before."
  while true; do
    ask "Did you use Horizon (the launcher or its game) before installing Horizon M1? Type y or n:"
    [[ "$REPLY" == [yYnN] ]] && break
  done
  [[ "$REPLY" == [yY] ]] || ALL=1
  GHAD=$(( 1 - ALL ))
  print ""
fi

print "This moves to the Trash:"
if (( ALL )); then
  print "  $APP, ~/Applications/Horizon M1.app,"
  print "  and the launcher folder with the installed builds."
  if [[ -n "$INSTID" && "${B[m1instance]:-0}" != 1 ]]; then print "  the Horizon M1 instance (you are asked about its worlds)"; fi
else
  print "  ~/Applications/Horizon M1.app and the Horizon M1 helper folder"
  if [[ -n "$INSTID" && "${B[m1instance]:-0}" != 1 ]]; then print "  the Horizon M1 instance (its settings and packs; you are asked about its worlds)"; fi
  for t in $MINE; do
    if [[ -d "$LDIR/versions/$t" ]]; then print "  the build $t"; fi
  done
  [[ "${B[minecraft]:-1}" == 0 && -d "$LDIR/minecraft" ]] && print "  the Minecraft files Horizon M1 downloaded"
  [[ "${B[app]:-1}" == 0 ]] && print "  $APP"
  print "You had Horizon before, so your launcher, its other versions and your accounts stay,"
  print "and its settings go back to what they were."
fi
ask "Continue? (y/n)"
[[ "$REPLY" == [yY]* ]] || { print "Nothing changed."; exit 0; }

# The Horizon M1 instance, before the launcher goes: its worlds and changed files only after a confirm. The
# default Horizon instance is not touched. An instance the player already had under that name is only unpinned.
if [[ -n "$INSTID" ]]; then
  if [[ "${B[m1instance]:-0}" == 1 ]]; then
    for f in $ITRASH; do trash "$IHOME/$f" >/dev/null; done
    [[ -x "$CLI" ]] && "$CLI" instance version "$INSTID" latest >/dev/null 2>&1 || true
    print "  kept your own $INSTID instance (Horizon M1's unchanged files removed, version pin back to latest)"
  elif [[ -d "$IHOME" ]]; then
    GO=1
    if (( IWORLDS + ${#IKEPT} )); then
      print ""
      print "The Horizon M1 instance holds $IWORLDS worlds and ${#IKEPT} settings or files you changed:"
      for f in $IKEPT; do print "  $f"; done
      ask "Move the instance (worlds and all) to the Trash? Type DELETE to do it, or press Return to keep it:"
      [[ "$REPLY" == DELETE ]] || GO=0
    fi
    if (( GO )); then
      trash "$IHOME"
      # The launcher forgets an instance whose folder is gone, and its pin with it.
      [[ -x "$CLI" ]] && "$CLI" instance list >/dev/null 2>&1 || true
    else
      [[ -x "$CLI" ]] && "$CLI" instance version "$INSTID" latest >/dev/null 2>&1 || true
      print "  kept: $IHOME (it follows the newest Horizon version again)"
    fi
  fi
  rmdir "$GDIR/instances" 2>/dev/null || true
fi

if (( ALL )); then
  trash "$APP"
  trash "$HOME/Applications/Horizon M1.app"
  trash "$HOME/Applications/Horizon Offline.app"   # made by older installers
  trash "$LDIR"
else
  # The launcher settings first, while the CLI and the versions they name are still there.
  if [[ -x "$CLI" && ( "$PROFILE" == default || -e "$M1DIR/settings-changed" ) ]]; then
    PIN=${B[pin]:-}; [[ "$PIN" == - ]] && PIN=
    if [[ -z "$PIN" ]] || ! "$CLI" instance version horizon "$PIN" >/dev/null 2>&1; then
      "$CLI" instance version horizon latest >/dev/null 2>&1 || true
    fi
    if [[ -n "${B[instance]:-}" && "${B[instance]}" != - ]]; then
      "$CLI" instance select "${B[instance]}" >/dev/null 2>&1 || true
    fi
    SEL=${B[selected]:-}
    if [[ -n "$SEL" && -z "${MINE[(r)$SEL]:-}" ]]; then
      "$CLI" settings selected-version "$SEL" >/dev/null 2>&1 || true
    fi
    # Horizon's defaults (on) when the installer saw no launcher settings.
    [[ "${B[install_new]:-true}" == false ]] && V=off || V=on
    "$CLI" settings install-new-versions $V >/dev/null 2>&1 || true
    [[ "${B[prune]:-true}" == false ]] && V=off || V=on
    "$CLI" settings prune-old-versions $V >/dev/null 2>&1 || true
    print "  launcher settings restored"
  fi
  for t in $MINE; do trash "$LDIR/versions/$t"; done
  [[ "${B[minecraft]:-1}" == 0 ]] && trash "$LDIR/minecraft"
  trash "$HOME/Applications/Horizon M1.app"
  trash "$HOME/Applications/Horizon Offline.app"   # made by older installers
  [[ "${B[app]:-1}" == 0 ]] && trash "$APP"
fi

print ""
# A game folder that only the instance created (nothing else in it) goes away without a question.
[[ "$GHAD" == 0 && -d "$GDIR" ]] && rmdir "$GDIR" 2>/dev/null || true
if [[ "$GHAD" == 0 && ! -d "$GDIR" ]]; then
  :
elif [[ "$GHAD" == 0 ]]; then
  print "Your worlds, settings and resource packs are in ~/Library/Application Support/horizon."
  ask "Move them to the Trash too? Type DELETE to do it, or just press Return to keep them:"
  if [[ "$REPLY" == DELETE ]]; then
    trash "$GDIR"
  else
    print "  kept: $GDIR"
  fi
elif (( ${#TRASH} + ${#KEPT} )); then
  print "Horizon M1 added ${#TRASH} files to your game folder that are still unchanged (resource packs, the shader, settings files)."
  if (( ${#KEPT} )); then
    print "These ${#KEPT} files stay, because you changed them (or Horizon M1 has no record of them):"
    for f in $KEPT; do print "  $f"; done
  fi
  ask "Move the ${#TRASH} unchanged files to the Trash? Your worlds and your own files stay. (y/n)"
  if [[ "$REPLY" == [yY]* ]]; then
    # Take the removed packs out of the enabled list. If the shader is Horizon M1's, put back the one picked
    # before Horizon M1 (none when there was none).
    /usr/bin/osascript -l JavaScript - "$GDIR" "$ADDF" "${B[shader]:-}" <<'JS' >/dev/null || print "  could not update options.txt"
ObjC.import('Foundation');
function run(argv) {
  const [gd, addedF, before] = argv;
  const read = p => { const s = $.NSString.stringWithContentsOfFileEncodingError(p, $.NSUTF8StringEncoding, null); return s.isNil() ? null : s.js; };
  const write = (p, t) => { if (!$(t).writeToFileAtomicallyEncodingError(p, true, $.NSUTF8StringEncoding, null)) throw new Error('cannot write ' + p); };
  const added = read(addedF).split('\n').filter(Boolean);
  const packs = added.filter(a => a.startsWith('resourcepacks/')).map(a => 'file/' + a.slice(14));
  const shaders = added.filter(a => a.startsWith('shaderpacks/')).map(a => a.slice(12));
  const edit = (p, f) => { const t = read(p); if (t === null) return; const out = t.split('\n').map(f).join('\n'); if (out !== t) write(p, out); };
  edit(gd + '/options.txt', l => {
    if (!l.startsWith('resourcePacks:')) return l;
    try { return 'resourcePacks:' + JSON.stringify(JSON.parse(l.slice(14)).filter(p => !packs.includes(p))); } catch (e) { return l; }
  });
  edit(gd + '/horizon-graphics.txt', l => l.startsWith('pickedShaderPack:') && shaders.includes(l.slice(17)) ? 'pickedShaderPack:' + (before || '') : l);
  return '';
}
JS
    for f in $TRASH; do trash "$GDIR/$f" >/dev/null; done
    print "  moved ${#TRASH} files to the Trash"
  else
    print "  kept: $GDIR"
  fi
else
  print "  kept your game folder: $GDIR"
fi
# Last: the helper folder holds the record read above.
(( ALL )) || trash "$M1DIR"
print ""
print -P "%F{green}%BDone.%b%f Empty the Trash to free the space. You can close this window."
