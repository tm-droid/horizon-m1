#!/bin/zsh
# Foreground real-profile bench with one summary line. Waits internally: call it with run_in_background,
# never poll. Full output goes to outputs/bench/<timestamp>.log (gitignored).
#   tools/bench-run.sh <real.py args>        e.g. --uncapped --tag t1 --order 'X5,X5@x' --variant 'x:gfx.uploadBudgetKiB=4096'
#   tools/bench-run.sh --summarize <runs-real/*.json ...>   summary of existing results (no game launch)
# Output: PASS|FAIL tag=<tag> runs=<valid>/<n> static_fps=<med> flight_fps=<med> flight_1%low=<med> flight_p99_ms=<med> foot_peak_MB=<max> log=<path>
set -u
R=${0:A:h:h}
B=$R/outputs/bench-2026-11-10
fail() { echo "FAIL $1" >&2; echo "FAIL $1"; exit 1; }

summarize() { # $1 = log path, $2 = tag, rest = json files
  local log=$1 tag=$2; shift 2
  /usr/bin/python3 - "$log" "$tag" "$@" <<'PY'
import json, statistics as S, sys
log, tag, files = sys.argv[1], sys.argv[2], sys.argv[3:]
rs = []
for f in files:
    try: rs.append(json.load(open(f)))
    except Exception: pass
ok = [r for r in rs if r.get("valid")]
def med(path):
    v = []
    for r in ok:
        x = r
        for k in path:
            x = x.get(k) if isinstance(x, dict) else None
        if isinstance(x, (int, float)): v.append(x)
    return f"{S.median(v):.1f}" if v else "na"
fp = [r["footprint_peak_MB"] for r in ok if "footprint_peak_MB" in r]
t = tag or (rs[0].get("tag") if rs else "?")
status = "PASS" if ok and len(ok) == len(rs) else "FAIL"
print(f"{status} tag={t} runs={len(ok)}/{len(rs)} static_fps={med(['static','avg_fps'])} flight_fps={med(['flight','avg_fps'])} "
      f"flight_1%low={med(['flight','low_1pct_fps'])} flight_p99_ms={med(['flight','p99_ms'])} foot_peak_MB={max(fp) if fp else 'na'} log={log}")
sys.exit(0 if status == "PASS" else 1)
PY
}

if [[ "${1:-}" == --summarize ]]; then
  shift; [[ $# -gt 0 ]] || fail "usage: bench-run.sh --summarize <json...>"
  for f in "$@"; do [[ -f $f ]] || fail "no such file: $f"; done
  summarize "-" "" "$@"; exit $?
fi
[[ $# -gt 0 ]] || fail "usage: bench-run.sh <real.py args> | --summarize <json...>"
[[ -f $B/real.py ]] || fail "missing $B/real.py"

# Power gate: refuse on battery power below 30%, or if another game/bench is running (8 GB RAM: one at a time).
pm=$(pmset -g batt)
pct=$(echo "$pm" | grep -o '[0-9]*%' | head -1 | tr -d %)
if echo "$pm" | grep -q "Battery Power" && [[ -n $pct && $pct -lt 30 ]]; then fail "on battery at ${pct}% (<30%), plug in"; fi
pgrep -qx horizon-client && fail "horizon-client already running, quit it first"
pgrep -qf 'python3.* real\.py' && fail "another real.py bench is running"

mkdir -p $R/outputs/bench
ts=$(date +%Y%m%d-%H%M%S); log=$R/outputs/bench/$ts.log; mark=$R/outputs/bench/.mark-$ts
tag=r; i=1; while (( i < $# )); do [[ ${@[i]} == --tag ]] && tag=${@[i+1]}; i=$((i+1)); done
touch $mark
(cd $B && /usr/bin/env python3 -u real.py "$@") >$log 2>&1; rc=$?
files=(${(f)"$(find $B/runs-real -name '*.json' -newer $mark 2>/dev/null | sort)"})
rm -f $mark
if (( rc != 0 )); then echo "FAIL tag=$tag exit=$rc last: $(tail -1 $log | cut -c1-160) log=$log"; exit $rc; fi
(( ${#files} > 0 )) || fail "tag=$tag real.py exited 0 but wrote no runs-real/*.json (flags like --check-stage?) log=$log"
summarize $log $tag $files
