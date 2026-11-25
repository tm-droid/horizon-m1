#!/bin/zsh
# What the "Horizon M1" app runs. First, at most once a day, it asks GitHub whether a newer Horizon M1 build
# is out and offers to update (Update / Later / Skip this version). Then it starts the game the way the
# installer set up: offline as the picked player name, or the Horizon launcher for a Microsoft account.
# No internet or GitHub down: the check is skipped quietly. Turn checks off: touch "$M/no-updates".
set -u
L="${HORIZON_LAUNCHER_HOME:-$HOME/Library/Application Support/horizon-launcher}"
M="$L/horizon-m1"
APP="${HM1_APP:-/Applications/Horizon.app}"
REPO="tm-droid/horizon-m1"
# Same file name in every release, so this URL always serves the newest build's manifest.
MANIFEST="${HM1_MANIFEST_URL:-https://github.com/$REPO/releases/latest/download/horizon-m1.json}"
INSTALL="https://raw.githubusercontent.com/$REPO/main/install.sh"

check_update() {
  [[ -e "$M/no-updates" ]] && return
  [[ -z "${HM1_MANIFEST_URL:-}" && -n "$(find "$M/last-check" -mmin -1200 2>/dev/null)" ]] && return
  local json out new short old b
  json=$(curl -fsSL --max-time 5 "$MANIFEST" 2>/dev/null) || return
  : > "$M/last-check"
  # JavaScript for Automation parses the JSON (built into macOS; python3 may be a developer-tools stub).
  out=$(osascript -l JavaScript -e 'function run(a) {
    const m = JSON.parse(a[0]); return (m.tag || "") + " " + (m.short || "");
  }' "$json" 2>/dev/null) || return
  read -r new short <<<"$out"
  # The manifest is downloaded text: only plain build names go any further.
  [[ "$new" =~ '^[A-Za-z0-9._-]+$' && "$short" =~ '^[A-Za-z0-9._-]+$' ]] || return
  old=$(cat "$M/version.txt" 2>/dev/null)
  [[ -n "$new" && "$new" != "$old" && "$new" != "$(cat "$M/skipped.txt" 2>/dev/null)" ]] || return
  # "Later" is the cancel button: it and Escape make osascript fail, and the game just starts. The texts go in
  # as arguments (never spliced into the script).
  b=$(osascript - "$short" "${${old##*-m1-}%-*}" "$APP/Contents/Resources/horizon.icns" 2>/dev/null <<'AS'
on run argv
  set msg to "Horizon M1 " & item 1 of argv & " is out (you have " & item 2 of argv & ")." & return & return & "Update now? It takes a few minutes in a Terminal window. Your worlds and settings are kept."
  return button returned of (display dialog msg with title "Horizon M1" buttons {"Skip this version", "Later", "Update"} default button "Update" cancel button "Later" with icon POSIX file (item 3 of argv))
end run
AS
  ) || return
  case "$b" in
    Update)
      # A .command file made here carries no quarantine flag, so Terminal opens it without warnings or
      # automation prompts. The installer reuses the saved answers and starts the game when it is done.
      # HM1_WAIT_PID: the installer waits (bounded) for this script, then for the game and launcher, to exit.
      print -r -- "#!/bin/zsh
HM1_WAIT_PID=$$ HM1_START=1 zsh -c \"\$(curl -fsSL $INSTALL)\"" > "$M/update.command"
      chmod +x "$M/update.command"
      open "$M/update.command"
      exit 0 ;;
    "Skip this version") print -r -- "$new" > "$M/skipped.txt" ;;
  esac
}

check_update
MODE=$(cat "$M/mode.txt" 2>/dev/null) || { [[ -e "$M/player.txt" ]] && MODE=offline || MODE=microsoft; }
if [[ "$MODE" == offline ]]; then
  "$M/play-offline.sh" || true    # it shows its own alert on failure
elif [[ "$(cat "$M/profile.txt" 2>/dev/null)" == instance && -s "$M/instance.txt" ]]; then
  # Horizon M1's own launcher instance: start it directly, whatever instance the launcher has selected.
  CLI="${HM1_CLI:-$APP/Contents/MacOS/horizon-launcher}"
  mkdir -p "$M"
  nohup "$CLI" play --instance "$(cat "$M/instance.txt")" >"$M/play.out" 2>&1 &
  P=$!
  disown
  sleep 4
  # Stopped within seconds: not signed in, or the instance is gone. Show the launcher instead.
  kill -0 $P 2>/dev/null || { osascript -e 'display alert "Horizon M1" message "Horizon could not start. The launcher opens: sign in, pick the Horizon M1 instance and press Play."' >/dev/null 2>&1; open "$APP"; }
else
  open "$APP"
fi
