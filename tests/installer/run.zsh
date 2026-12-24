#!/bin/zsh
# One entry point for the installer, updater and uninstaller tests: zsh tests/installer/run.zsh [scenario ...]
#   s1 (instance profile, 33 checks) and scenarios a) to i), see scenarios.zsh. Prints SCENARIO PASS/FAIL per
#   scenario (the failing checks and the tail of the log for a failing one) and a final RESULT line; exit 1 on any FAIL.
# Only throwaway folders under /private/tmp are written (HM1_TEST_ROOT, default /private/tmp/claude-503/i2/run); the live
# Horizon setup is not touched and the game is never started. No network unless HM1_TEST_NET=1 (adds the "net" scenario).
# Launcher: the real /Applications/Horizon.app when it exists (read and exec only), else tests/installer/stub-cli.zsh.
# HM1_TEST_STUB=1 forces the stub (what CI uses). HM1_TEST_VERBOSE=1 prints every check.
set -u
REPO="${HM1_REPO:-${0:A:h:h:h}}"
ROOT="${HM1_TEST_ROOT:-/private/tmp/claude-503/i2/run}"
LOGS="$ROOT.logs"
source "$REPO/tests/installer/lib.zsh"
source "$REPO/tests/installer/scenarios.zsh"
rm -rf "$LOGS"; mkdir -p "$LOGS"
setup_root
PACKMB=1
TAGN=native-abc1234-m1-daily7-fix11-dddd
mkpkg $TAG1 daily7-fix8 "$ROOT/p1"; mkpkg $TAG2 daily7-fix9 "$ROOT/p2"; mkpkg $TAG3 daily7-fix10 "$ROOT/p3"; mkpkg $TAGN daily7-fix11 "$ROOT/pn" nopre
P1="$ROOT/p1/Horizon M1"; P2="$ROOT/p2/Horizon M1"; P3="$ROOT/p3/Horizon M1"; PN="$ROOT/pn/Horizon M1"
Z1="$ROOT/z1.zip"; Z2="$ROOT/z2.zip"; Z3="$ROOT/z3.zip"
mkzip "$ROOT/p1" "$Z1"; mkzip "$ROOT/p2" "$Z2"; mkzip "$ROOT/p3" "$Z3"

typeset -a SUMMARY; NFAIL=0
run_scenario() {   # <label> <function>
  local label=$1 fn=$2 f0=$FAILS log="$LOGS/${2#sc_}.log" t0=$SECONDS
  print -r -- "--- $label"
  $fn > "$log" 2>&1
  if (( FAILS == f0 )); then
    SUMMARY+=("PASS  $label ($(grep -c '^PASS' "$log") checks, $(( SECONDS - t0 )) s)"); print "SCENARIO PASS  $label"
  else
    SUMMARY+=("FAIL  $label ($(( FAILS - f0 )) failed)"); NFAIL=$((NFAIL+1)); print "SCENARIO FAIL  $label"
    grep -v '^PASS' "$log" | head -25
  fi
  [[ -z "${HM1_TEST_VERBOSE:-}" ]] || cat "$log"
}

want() { (( ${#WANT} == 0 )) || (( ${WANT[(Ie)$1]} )); }
WANT=("$@")

if want s1; then
  print -r -- "--- s1 instance profile (s1_instance_test.zsh)"
  t0=$SECONDS
  HM1_TEST_ROOT="$ROOT-s1" zsh "$REPO/tests/installer/s1_instance_test.zsh" > "$LOGS/s1.log" 2>&1; rc=$?
  if (( rc == 0 )); then SUMMARY+=("PASS  s1 instance profile ($(grep -c '^PASS' "$LOGS/s1.log") checks, $(( SECONDS - t0 )) s)"); print "SCENARIO PASS  s1"
  else SUMMARY+=("FAIL  s1 instance profile"); NFAIL=$((NFAIL+1)); print "SCENARIO FAIL  s1"; grep -v '^PASS\|^INFO' "$LOGS/s1.log" | head -25; fi
fi
want a && run_scenario "a clean Mac: install.sh -> install.command with HM1_ZIP, both profiles" sc_a
want b && run_scenario "b bad SHA-256: refused, nothing written" sc_b
want c && run_scenario "c low disk: refused before writing" sc_c
want d && run_scenario "d game or launcher running: wait then refuse; HM1_WAIT_PID proceeds" sc_d
want e && run_scenario "e interrupted install (killed mid-copy): re-run completes, app intact" sc_e
want f && run_scenario "f concurrent install: second refuses on the lock" sc_f
want g && run_scenario "g update old -> new via start.sh: pinned, pruned, player files untouched" sc_g
want h && run_scenario "h uninstall after player edits: edits and worlds kept, rest restored" sc_h
want i && run_scenario "i offline prepare without Minecraft: clean failure, no download" sc_i
(( STUB )) && want j && run_scenario "j first offline install: the build gets the prepared game files" sc_j
if [[ -n "${HM1_TEST_NET:-}" ]]; then want net && run_scenario "net latest release manifest (HM1_TEST_NET=1)" sc_net
else print -r -- "--- net: skipped (set HM1_TEST_NET=1)"; fi

print ""
print "launcher: $( (( STUB )) && print stub || print real )"
print -l -- $SUMMARY
if (( NFAIL )); then print "RESULT: FAIL ($NFAIL of ${#SUMMARY} scenarios failed)"; exit 1; fi
print "RESULT: PASS (${#SUMMARY} scenarios)"
