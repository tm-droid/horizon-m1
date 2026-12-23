#!/bin/zsh
# Horizon M1 one-line installer. Paste into Terminal:
#   zsh -c "$(curl -fsSL https://tm-droid.github.io/horizon-m1/i)"
# (the same file as https://raw.githubusercontent.com/tm-droid/horizon-m1/main/install.sh)
# Downloads the latest release zip, checks its SHA-256, unzips it to a temporary folder and runs
# "Install Horizon M1.command" from there. Files fetched with curl carry no quarantine flag, so macOS
# shows no "unidentified developer" warning. Run the same line again to update; worlds are kept.
# Optional: HM1_LOOK=1|2 HM1_MODE=1|2 HM1_NAME=<player> answer the installer's questions,
# HM1_ASK=1 asks them again on an update, HM1_START=1 starts the game at the end,
# HM1_PROFILE=instance|default picks where it installs (new installs: their own "Horizon M1" launcher instance),
# HM1_ZIP=<path to a downloaded Horizon-M1 zip> skips the download.
# The zip comes from releases/latest/download (fixed file names, no API rate limit); the GitHub API is only a fallback.
set -eu

REPO="tm-droid/horizon-m1"
die() { print -P "%F{red}%BError:%b%f $*" >&2; print "Need help? Message whoever sent you Horizon, or open an issue: https://github.com/$REPO/issues" >&2; exit 1; }

[[ "$(uname -m)" == arm64 ]] || die "Horizon M1 is for Apple Silicon Macs (M1/M2/M3/M4) only."
FREE_KB=$(df -k "$HOME" | awk 'NR==2 {print $4}')
(( FREE_KB > 3 * 1024 * 1024 )) || die "Horizon M1 needs about 3 GB of free disk space. Free some up, then run this again."

TMP=$(mktemp -d "${TMPDIR:-/tmp}/horizon-m1.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

# --- parse begin (the test in the scratch dir extracts this block)
# Fixed asset names: releases/latest/download/<name> always serves the newest release and has no API rate limit.
LATEST="${HM1_RELEASE_BASE:-https://github.com/$REPO/releases/latest/download}"
CURL=(curl -fsSL --retry 3 --connect-timeout 15)
# JavaScript for Automation parses the JSON (built into macOS, unlike python3 on Macs without developer tools).
# Both print one field per line; an empty field stays an empty line (read them with ${(@f)...}).
parse_manifest() {   # horizon-m1.json -> <tag> <sha256> <size>
  /usr/bin/osascript -l JavaScript -e 'function run(a) { const m = JSON.parse(a[0]); return (m.tag || "") + "\n" + (m.sha256 || "") + "\n" + (m.size || 0); }' "$1"
}
parse_api() {        # GitHub API release JSON -> <zip url> <digest> <tag>
  /usr/bin/osascript -l JavaScript -e 'function run(a) {
    const j = JSON.parse(a[0]), z = (j.assets || []).find(x => x.name.endsWith(".zip"));
    return z ? z.browser_download_url + "\n" + (z.digest || "") + "\n" + j.tag_name : "";
  }' "$1"
}
# The zip's expected SHA-256: $1 is the digest from the release data (empty when there is none), then the
# release's Horizon-M1.zip.sha256 asset ($2 = its base URL) is used. Prints it in lower case; fails when
# neither gives a valid one.
want_sha() {
  local d=${1#sha256:} f
  if [[ "$d" =~ '^[0-9a-fA-F]{64}$' ]]; then print -r -- ${(L)d}; return 0; fi
  f=$("$CURL[@]" "$2/Horizon-M1.zip.sha256" 2>/dev/null) || return 1
  f=${${=f}[1]:-}
  [[ "$f" =~ '^[0-9a-fA-F]{64}$' ]] || return 1
  print -r -- ${(L)f}
}
# Free KiB where $1 lives, counting APFS purgeable space (df does not); falls back to df.
free_kb() {
  local b; b=$(/usr/bin/osascript -l JavaScript -e 'ObjC.import("Foundation");
    function run(a){const k="NSURLVolumeAvailableCapacityForImportantUsageKey";
    const d=$.NSURL.fileURLWithPath(a[0]).resourceValuesForKeysError($([k]),null);
    return d.isNil()?"":String(ObjC.unwrap(d.objectForKey(k)))}' "$1" 2>/dev/null)
  if [[ "$b" == <-> ]]; then print $(( b / 1024 )); else df -k "$1" | awk 'NR==2 {print $4}'; fi
}
# --- parse end

if [[ -n "${HM1_ZIP:-}" ]]; then
  ZIP="$HM1_ZIP"
  [[ -f "$ZIP" ]] || die "No file at $ZIP"
else
  print -P "%B==>%b Looking up the latest Horizon M1 release"
  # Resolve "latest" to one concrete release once, so the manifest and the zip cannot come from two releases.
  LOC=$(curl -s --connect-timeout 15 -o /dev/null -w '%{redirect_url}' "$LATEST/horizon-m1.json" 2>/dev/null) || LOC=
  RELBASE=${LOC%/horizon-m1.json}
  [[ "$LOC" == */horizon-m1.json ]] || RELBASE=
  [[ -z "${HM1_RELEASE_BASE:-}" || -n "$RELBASE" ]] || RELBASE=$LATEST
  MAN=; [[ -z "$RELBASE" ]] || MAN=$("$CURL[@]" "$RELBASE/horizon-m1.json" 2>/dev/null) || MAN=
  # `|| F=()`: under set -e a parser given nothing would end the script here, silently, before the fallback below.
  F=("${(@f)$(parse_manifest "$MAN" 2>/dev/null)}") || F=()
  REL=${F[1]:-}; DIG=${F[2]:-}; SIZE=${F[3]:-0}; URL="$RELBASE/Horizon-M1.zip"
  if [[ -z "$REL" ]]; then
    # No manifest: fall back to the GitHub API (60 requests per hour per IP).
    JSON=$("$CURL[@]" "https://api.github.com/repos/$REPO/releases/latest") \
      || die "Could not reach GitHub (no network, or GitHub's rate limit for your network). Check your internet connection, wait a few minutes, then run this again."
    A=("${(@f)$(parse_api "$JSON" 2>/dev/null)}") || A=()
    URL=${A[1]:-}; DIG=${A[2]:-}; REL=${A[3]:-}; SIZE=0; RELBASE=${URL%/*}
    [[ -n "$URL" ]] || die "The latest release has no zip. Download it by hand: https://github.com/$REPO/releases/latest"
  fi
  WANT=$(want_sha "$DIG" "$RELBASE") || die "Could not get the checksum of the download from GitHub (network problem, nothing is wrong with your Mac). Run this again."
  (( $(free_kb "$TMP") > (SIZE > 0 ? SIZE / 1024 * 3 : 650 * 1024) + 512 * 1024 )) \
    || die "Not enough free disk space for the download and its unzipped copy. Free some up, then run this again."
  ZIP="$TMP/${URL:t}"
  V=$REL; [[ "$V" == *-m1-* ]] && V=${${V##*-m1-}%-*}   # manifest tag is the build tag; the API tag is m1-<short>
  print -P "%B==>%b Downloading Horizon M1 ${V#m1-} (about 210 MB)"
  curl -fL# --retry 3 --connect-timeout 15 -C - -o "$ZIP" "$URL" || die "The download failed (network problem). Run this again."
  GOT=$(shasum -a 256 "$ZIP" | awk '{print $1}')
  [[ "$WANT" == "$GOT" ]] || die "The download is damaged (checksum mismatch: expected ${WANT[1,12]}..., got ${GOT[1,12]}...). Run this again."
  print -P "%B==>%b Checksum OK"
fi
# The installer checks the free disk space against this and the unzipped size.
export HM1_ZIP_KB=$(( $(stat -f %z "$ZIP") / 1024 ))

print -P "%B==>%b Unzipping"
ditto -x -k "$ZIP" "$TMP/unzipped" || die "Could not unzip ${ZIP:t}."
INST=("$TMP"/unzipped/*/"Install Horizon M1.command"(N))
(( ${#INST} == 1 )) || die "The zip has no installer in it."
zsh "$INST[1]"
