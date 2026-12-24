#!/bin/zsh
# Stand-in for /Applications/Horizon.app/Contents/MacOS/horizon-launcher, used by tests/installer/run.zsh when the
# real launcher is not available (CI) or HM1_TEST_STUB=1. It implements only the subcommands the installer,
# uninstaller and start.sh call, keeps its state in settings.json and instances.json inside HORIZON_LAUNCHER_HOME
# (simple text, written only when something changes, like the real launcher), and appends every call to
# $HM1_STUB_LOG when that is set. It never starts a game.
set -u
L="${HORIZON_LAUNCHER_HOME:?}"; G="${HORIZON_HOME:?}"
S="$L/settings.json"; I="$L/instances.json"
[[ -n "${HM1_STUB_LOG:-}" ]] && print -r -- "$*" >> "$HM1_STUB_LOG"
fail() { print -u2 -- "error: $*"; exit 1; }

# settings.json: "key: value" lines, the same text `settings` prints.
rd() { [[ -f "$S" ]] && sed -n "s/^$1: //p" "$S" | head -1; return 0; }
SEL=$(rd selected_version); NEWV=$(rd install_new_versions); PRUNE=$(rd prune_old_versions); MCD=$(rd minecraft_dir)
: ${SEL:=null} ${NEWV:=true} ${PRUNE:=true} ${MCD:=null}
installed() { [[ -d "$L/versions/$1" ]]; }
wr_settings() { mkdir -p "$L"; print -r -- "selected_version: $SEL
minecraft_dir: $MCD
install_new_versions: $NEWV
prune_old_versions: $PRUNE" > "$S"; }
onoff() { case "$1" in on|true) print true ;; off|false) print false ;; *) fail "expected on or off" ;; esac; }

# instances.json: own|<id>|<name>|<version or ->, def|<version or ->, sel|<id>
typeset -a OWN; DEFV=-; ISEL=
if [[ -f "$I" ]]; then
  while IFS='|' read -r k a b c; do
    case "$k" in own) OWN+=("$a|$b|$c") ;; def) DEFV=$a ;; sel) ISEL=$a ;; esac
  done < "$I"
fi
wr_inst() {
  mkdir -p "$L"
  { for o in $OWN; do print -r -- "own|$o"; done; [[ "$DEFV" == - ]] || print "def|$DEFV"; [[ -z "$ISEL" ]] || print "sel|$ISEL"; } > "$I"
}
# The launcher forgets an instance whose folder is gone.
forget_gone() {
  local o keep; typeset -a K
  for o in $OWN; do [[ -d "$G/instances/${o%%|*}" ]] && K+=("$o") || { [[ "$ISEL" == "${o%%|*}" ]] && ISEL=; }; done
  OWN=("${K[@]}")
}
jv() { [[ "$1" == - || -z "$1" ]] && print null || print "\"$1\""; }
list_json() {
  local o id nm v sel first=1
  print "["
  sel=horizon; [[ -z "$ISEL" ]] || sel=$ISEL
  emit() {   # id name kind home version
    (( first )) || print "  },"; first=0
    print "  {
    \"id\": \"$1\",
    \"name\": \"$2\",
    \"kind\": \"$3\",
    \"home\": \"$4\",
    \"icon\": null,
    \"group\": null,
    \"selected\": $([[ "$sel" == "$1" ]] && print true || print false),
    \"version\": $(jv "$5"),
    \"version_label\": null,
    \"java\": null,
    \"played_secs\": 0,
    \"last_played_ms\": null"
  }
  emit horizon Horizon default "$G" "$DEFV"
  for o in $OWN; do id=${o%%|*}; nm=${${o#*|}%%|*}; v=${o##*|}; emit "$id" "$nm" own "$G/instances/$id" "$v"; done
  print "  }"; print "]"
}

case "${1:-}" in
  --version) print "horizon-launcher 0.0.0-stub" ;;
  settings)
    shift
    case "${1:-}" in
      "") ;;
      selected-version) installed "${2:-}" || fail "${2:-} is not installed."; SEL="\"$2\""; wr_settings ;;
      install-new-versions) NEWV=$(onoff "${2:-}") || exit 1; wr_settings ;;
      prune-old-versions) PRUNE=$(onoff "${2:-}") || exit 1; wr_settings ;;
      minecraft-dir) MCD="\"${2:-}\""; wr_settings ;;
      *) fail "unknown setting $1" ;;
    esac
    if [[ "$SEL" == null ]]; then   # like the launcher: the newest installed build when none was picked
      b=$(find "$L/versions" -mindepth 2 -maxdepth 2 -name .installed 2>/dev/null | sort | tail -1)
      [[ -z "$b" ]] || SEL="\"${b:h:t}\""
    fi
    print "selected_version: $SEL
minecraft_dir: $MCD
install_new_versions: $NEWV
prune_old_versions: $PRUNE" ;;
  instance)
    shift
    JSON=0; [[ "${1:-}" == --json ]] && { JSON=1; shift; }
    case "${1:-}" in
      --help) print "instance subcommands: list create version select" ;;
      list) forget_gone; [[ -f "$I" ]] && wr_inst; (( JSON )) && list_json || list_json | grep '"id"' ;;
      create)
        nm=${2:?name}; id=${${(L)nm}// /-}
        for o in $OWN; do [[ "${o%%|*}" == "$id" ]] && fail "instance $id exists"; done
        OWN+=("$id|$nm|-"); mkdir -p "$G/instances/$id"
        [[ -f "$G/options.txt" ]] && cp "$G/options.txt" "$G/instances/$id/options.txt"   # like the launcher
        wr_inst; print "  $nm ($id)" ;;
      version)
        id=${2:?id}; v=${3:?version}
        [[ "$v" == latest ]] && v=- || installed "$v" || fail "$v is not installed."
        if [[ "$id" == horizon ]]; then DEFV=$v
        else
          typeset -a N; f=0
          for o in $OWN; do [[ "${o%%|*}" == "$id" ]] && { N+=("${o%|*}|$v"); f=1; } || N+=("$o"); done
          (( f )) || fail "no instance $id"; OWN=("${N[@]}")
        fi
        wr_inst ;;
      select)
        id=${2:?id}; [[ "$id" == horizon ]] && ISEL= || ISEL=$id; wr_inst ;;
      *) fail "unknown instance command" ;;
    esac ;;
  versions)   # like the launcher: a build without game files gets a copy of another version's
    src=$(find "$L/versions" -mindepth 4 -maxdepth 4 -path '*/.local/horizon-client/26.3' 2>/dev/null | head -1)
    if [[ -n "${HM1_STUB_MC:-}" && -n "$src" ]]; then
      for v in "$L/versions/"*(N/); do [[ -d "$v/.local" ]] || cp -R "${src:h:h}" "$v/.local"; done
    fi ;;
  prepare)
    shift; V=; while (( $# )); do [[ "$1" == --version ]] && V=$2; shift; done
    [[ -d "$L/versions/$V/.local/horizon-client/26.3" ]] && exit 0
    if [[ -n "${HM1_STUB_MC:-}" ]]; then   # HM1_STUB_MC=<base>: Minecraft is there; the files go to the base release
      mkdir -p "$L/versions/$HM1_STUB_MC/.local/horizon-client/26.3"; print x > "$L/versions/$HM1_STUB_MC/.local/horizon-client/26.3/horizon-resources.json"
      print "$HM1_STUB_MC is prepared."; exit 0
    fi
    fail "Minecraft Java 26.3 was not found (stub)" ;;
  account) fail "stub: no sign-in" ;;
  *) print -u2 "stub: refusing '$*'"; exit 99 ;;
esac
