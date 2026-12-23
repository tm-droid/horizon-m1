# Horizon M1 installer hardening: research, recipes, tests, profile isolation (2026-11-25)

Scope: `install.sh` (served as https://tm-droid.github.io/horizon-m1/i), `dist/install.command`, `dist/extras/start.sh`.
Nothing here was applied to the repo. Snippets marked TESTED were run on scratch dirs on macOS 27.2.1 (Darwin 27.2.0, APFS), never against the real install.
Confidence: H = primary source or tested here, M = one decent source or reasoned, L = inference.

## 0. Answer in short

1. Fetch with the redirect URL, not the API. `releases/latest/download/horizon-m1.json` answers 302 (TESTED) and the manifest already holds `sha256` and `size`. The `.sha256` asset is in `shasum -c` format. Drop `api.github.com`: no 60 req/h per-IP limit, no dependence on `digest`.
2. Replace `rm -rf /Applications/Horizon.app; ditto` with: stage next to the target, rename old to a backup, rename new into place, EXIT trap restores the backup (TESTED, 2.4).
3. Lock with `zsystem flock` (built into zsh, released by the kernel on any exit, TESTED). Fallback `shlock` or `mkdir`.
4. Disk check: ask for "available for important usage" (counts purgeable space) and re-check after unzip, when the real size is known (TESTED here: 34.79 GB plain vs 40.97 GB important vs `df` 34.8 GB).
5. Gatekeeper: the curl path is the only dependable one for an ad-hoc-signed app. curl leaves no quarantine xattr (TESTED, and Apple DTS says so). A quarantined ad-hoc app was blocked outright in recent macOS 26 tests.
6. Tests: throwaway `HOME` plus new `HM1_APP_DIR`/`HM1_CLI` overrides locally; the real end-to-end run belongs in GitHub Actions (`macos-latest` is an ephemeral arm64 VM). No Tart/UTM on the 8 GB Air.
7. Profile isolation: install into a dedicated "Horizon M1" instance and stop touching the player's default instance. The launcher's instance model already isolates exactly what the installer now overwrites (section 5).

## 1. How the current scripts map to the known problems

| Problem | Where | Fix |
|---|---|---|
| App replaced with no rollback | `dist/install.command:118` `rm -rf "$APP"; ditto ...` | 2.4 |
| Disk check once, 3 GB | `install.sh:17-18` | 2.2 |
| API `digest` for SHA, `.sha256` ignored, 60 req/h | `install.sh:28-42` | 2.1 |
| No concurrency lock | none | 2.3 |
| Update launched while the app quits | `start.sh:35-39` opens `update.command` then `exit 0`; installer `die`s at once on `pgrep` (`install.command:28-31`); `make_app` does `rm -rf "$OAPP"` while the applet may still run | 2.5 |
| `APP` hardcoded | `install.command:14`, `start.sh:9` | 2.6 |
| Writes into default instance | `install.command:172-252` (options.txt, horizon-graphics.txt, packs, shader pick) | section 5 |

Also: the brief says the line is `curl ... | zsh`, but README, site and `install.sh` all use `zsh -c "$(curl -fsSL URL)"`. Keep that form. It downloads the whole script before running anything (a truncated download cannot half-run) and leaves stdin on the terminal so `read` works. A `| zsh` pipe would make `read` eat script text. rustup solves this by wrapping everything in `main()` called on the last line, and reading prompts from `/dev/tty` (`rustup-init.sh` lines 70, 203, 928); Homebrew switches to non-interactive when `[[ ! -t 0 ]]` (`install.sh` line 135). (H)

## 2. Fix recipes (zsh)

### 2.1 Download: redirect URL, manifest SHA, `.sha256` fallback
Facts: unauthenticated REST requests are 60/h per originating IP (GitHub docs, H). The documented link form for a release asset is `https://github.com/<o>/<r>/releases/latest/download/<asset>` (H). That is a github.com web URL, not an API call, so the REST bucket does not apply (M: GitHub never says so in words; the 302 carries no `x-ratelimit-*` headers, TESTED for the manifest). `latest` skips drafts and pre-releases (M).

```zsh
REPO="tm-droid/horizon-m1"; LATEST="https://github.com/$REPO/releases/latest/download"
CURL=(curl -fsSL --proto '=https' --tlsv1.2 --retry 3 --connect-timeout 10)
# Resolve "latest" to a concrete release tag ONCE, so manifest and zip cannot come from two releases.
LOC=$(curl -s -o /dev/null -w '%{redirect_url}' "$LATEST/horizon-m1.json")   # TESTED: .../releases/download/m1-daily7-fix5/horizon-m1.json
[[ "$LOC" == https://github.com/$REPO/releases/download/*/horizon-m1.json ]] || die "No release found."
BASEURL=${LOC%/horizon-m1.json}
MAN=$($CURL "$BASEURL/horizon-m1.json") || die "Could not reach GitHub."
read -r WANT SIZE REL <<<"$(/usr/bin/osascript -l JavaScript -e 'function run(a){const m=JSON.parse(a[0]);return [m.sha256,m.size,m.short].join(" ")}' "$MAN")"
# Fallback: the .sha256 asset ("<hash>  Horizon-M1.zip", shasum -c format; TESTED)
[[ -n $WANT ]] || WANT=$($CURL "$BASEURL/Horizon-M1.zip.sha256" | awk '{print $1; exit}')
[[ $WANT =~ '^[0-9a-f]{64}$' ]] || die "No checksum published for this release."
ZIP="$TMP/Horizon-M1.zip"
curl -fL# --retry 3 -C - -o "$ZIP" "$BASEURL/Horizon-M1.zip" || die "The download failed. Run this again."
[[ $(stat -f%z "$ZIP") == $SIZE ]] || die "Download is the wrong size."
[[ $(shasum -a 256 "$ZIP" | awk '{print $1}') == $WANT ]] || die "Checksum mismatch."
```
Notes:
- The live manifest is `{"tag": "native-...-daily7-fix5-960d547ba1bd", "short": "daily7-fix5", "base": "...", "sha256": "b254...c79d", "size": 213928775}`; its sha256 equals the zip's GitHub `digest` and the `.sha256` asset (TESTED). The manifest `tag` is the build tag, not the release tag (`m1-daily7-fix5`), hence the redirect trick.
- `digest`: GitHub added it on 2025-06-03 and says digests are "generated at upload time" for "all uploaded release assets" (H). GitHub does not say whether older assets were backfilled; a zen-browser issue reports missing `digest` values (M). All four current releases of this repo have it (TESTED), so "empty for old assets" can only hit assets uploaded before 2025-06. The manifest path sidesteps the question.
- Trust: a checksum from the same release only detects corruption, not a hijacked release. The trust root is the Pages-hosted script. For tamper-resistance, have `release.sh` bake the expected SHA into the script published to Pages (two hosts must agree).
- `curl -C -` plus `--retry` resumes; use a stable cache dir (for example `~/Library/Caches/horizon-m1/`) instead of `mktemp -d` if resume across runs is wanted.

### 2.2 Disk space, APFS purgeable aware, checked twice
`df -k` reports 33978728 KB here and ignores APFS purgeable space. Cocoa's "important usage" capacity counts it (TESTED, `NSURLVolumeAvailableCapacityForImportantUsageKey`: 40974334951 B vs 34794217472 B plain):

```zsh
free_kb() {   # free KiB where $1 lives, counting purgeable space; falls back to df
  local b; b=$(/usr/bin/osascript -l JavaScript -e 'ObjC.import("Foundation");
    function run(a){const k="NSURLVolumeAvailableCapacityForImportantUsageKey";
    const d=$.NSURL.fileURLWithPath(a[0]).resourceValuesForKeysError($([k]),null);
    return d.isNil()?"":String(ObjC.unwrap(d.objectForKey(k)))}' "$1" 2>/dev/null)
  if [[ $b == <-> ]]; then print $(( b / 1024 )); else df -k "$1" | awk 'NR==2{print $4}'; fi
}
need_kb() { (( $(free_kb "$1") >= $2 )) || die "Need $(( $2 / 1048576 )) GB free on ${1}. Free some up, then run this again."; }
need_kb "$TMP"  $(( SIZE / 1024 * 3 + 512*1024 ))        # before download: zip + unzip + headroom
PAY_KB=$(du -sk "$TMP/unzipped" | awk '{print $1}')       # after unzip the real payload is known
need_kb "$HOME" $(( PAY_KB + 512*1024 ))                  # copy into Library/Application Support
need_kb "$APPDIR" $(( APP_KB * 2 + 64*1024 ))             # staged copy + old backup coexist
```
Purgeable space is reclaimed on demand for user-initiated writes, which is what Finder relies on (M). Homebrew and rustup do no disk check (read the sources, H), so this is a bonus, not a convention.

### 2.3 One installer at a time
```zsh
LOCKDIR="$HOME/Library/Application Support/horizon-launcher/horizon-m1"; mkdir -p "$LOCKDIR"
zmodload zsh/system
: >> "$LOCKDIR/install.lock"                       # zsystem flock does not create the file (TESTED)
zsystem flock -t 0 -f LOCKFD "$LOCKDIR/install.lock" \
  || die "Another Horizon M1 install or update is running. Wait for it to finish."
```
TESTED: a second concurrent process fails with "resource temporarily unavailable"; once the holder exits the lock is free again, so no stale-lock cleanup is needed (kernel `flock` dies with the process, also on kill -9). Keep the fd open: do not run the rest in a subshell that closes it. macOS has no `flock(1)`. `/usr/bin/shlock -f file -p $$` exists (TESTED: second call returns 1) but leaves a stale file after a hard kill and relies on a PID check, so prefer `zsystem flock`. `mkdir "$LOCKDIR/lock.d"` is the portable fallback but needs a stale-PID check. (H)

### 2.4 Atomic app replacement with rollback (TESTED)
Facts:
- `mv -f new Horizon.app` onto an existing non-empty directory moves `new` INSIDE it (TESTED). Never do that.
- macOS `mv` has no swap flag (TESTED, man page).
- A true atomic swap is `renamex_np(..., RENAME_SWAP)`, reachable only from C/Swift/ObjC; `exchangedata(2)` is deprecated in favour of `rename`/`renamex_np` (Apple xnu man page) (H).
- `NSFileManager replaceItemAt:` from JXA worked on a directory (TESTED: old path then held the new content). It relies on rename atomicity, so source and target must be on one volume (Cocoa-dev 2015, M).
- Two renames plus a backup are simpler and give a rollback; the gap is microseconds and the trap covers a crash:

```zsh
APPDIR=${HM1_APP_DIR:-/Applications}; APP="$APPDIR/Horizon.app"
STAGE="$APPDIR/.Horizon.app.new.$$"; BAK="$APPDIR/.Horizon.app.old.$$"; SWAPPED=0 DONE=0
cleanup() {
  local rc=$?
  if (( rc != 0 && SWAPPED )) && [[ -d $BAK ]]; then rm -rf "$APP"; mv "$BAK" "$APP"; print -u2 "Restored the previous Horizon launcher."; fi
  rm -rf "$STAGE" "$TMP"; (( DONE )) && rm -rf "$BAK"
  return $rc
}
trap cleanup EXIT
trap 'exit 130' INT; trap 'exit 143' TERM; trap 'exit 129' HUP   # so EXIT runs on Ctrl-C, kill, closed Terminal
ditto "$HERE/Horizon.app" "$STAGE" || die "Could not copy to $APPDIR (needs an admin account). Drag Horizon.app there by hand."
codesign --verify --deep --strict "$STAGE" 2>/dev/null || die "The launcher copy is damaged."   # verify BEFORE touching the old one
[[ -d $APP ]] && mv "$APP" "$BAK"
mv "$STAGE" "$APP"; SWAPPED=1
# ... rest of the install; set DONE=1 only after the last step (settings, instance, make_app) succeeded
```
TESTED with fake dirs: failure after the swap printed "rolled back" and v1 was back (rc=1); success left v2 and no leftovers; INT exits 130 with the EXIT trap run. Staging inside `$APPDIR` (same volume) is what makes the rename atomic; `/tmp` is not guaranteed to be on that volume. A non-admin user cannot write `/Applications`: fall back to `~/Applications/Horizon.app` and record it in `$M1DIR/app-path.txt` for `start.sh`.
Precedents:
- Ollama's macOS updater renames the bundle to `~/Library/Caches/ollama/backup/Ollama.app`, extracts the new one in place, and on failure deletes the partial bundle and renames the backup back; it verifies the code signature of the extracted zip (DeepWiki read of `app/updater`, M).
- Prism's macOS updater is Sparkle (`MacSparkleUpdater`); its separate `prism-updater` backs files up but shows no restore on failure (DeepWiki, M). Sparkle 1.12 notes list "rewrite file operations for updating an app to be atomic" (M).
- Homebrew's installer is not atomic and has no rollback: `set -u`, `abort()`, non-interactive when stdin is not a TTY, `trap '/usr/bin/sudo -k' EXIT` (H, read the source). Docker Desktop was not examined.
- The version folders in `install.command:128-140` already use `.partial` then `mv`: right shape, keep it.

### 2.5 Update while the app is quitting
`start.sh` opens `update.command` and exits, so installer and applet overlap. Fix both ends:
```zsh
# start.sh: hand over our PID
print -r -- "#!/bin/zsh
HM1_WAIT_PID=$$ HM1_START=1 zsh -c \"\$(curl -fsSL $INSTALL)\"" > "$M/update.command"
# install.command: replace the two immediate die() checks with a bounded wait
wait_gone() {   # $1 = description, rest = pgrep args; waits up to 20 s
  local i; for i in {1..40}; do pgrep "${@:2}" >/dev/null || return 0; sleep 0.5; done
  die "$1 is still running. Quit it, then run this again."
}
if [[ -n ${HM1_WAIT_PID:-} ]]; then for i in {1..40}; do kill -0 $HM1_WAIT_PID 2>/dev/null || break; sleep 0.5; done; fi
wait_gone "Horizon (the game)" -qx horizon-client
```
Do the same polling for the existing `pgrep -lf 'MacOS/horizon-launcher'` check. (M, reasoned; Sparkle's helper likewise waits for the host app to exit before replacing it.)

### 2.6 Make it testable
Add overrides, no behaviour change: `APPDIR=${HM1_APP_DIR:-/Applications}`, `CLI=${HM1_CLI:-$APP/Contents/MacOS/horizon-launcher}`, `HM1_RELEASE_BASE` (base URL for the "latest" redirect, for a local server), and `start.sh` reading `$M1DIR/app-path.txt`. `LDIR`, `GDIR` and `~/Applications` already derive from `$HOME`, so a throwaway `HOME` isolates them. The real launcher also honours `HORIZON_LAUNCHER_HOME` (`launcher/src/backend.rs:921`) and `HORIZON_HOME` (`backend.rs:2621`), so it can be pointed at scratch dirs (H, source). `HM1_ZIP` (skip download) and `HM1_MANIFEST_URL` (start.sh) already exist.

### 2.7 Idempotency checklist
- Re-run = same result: already true for version dirs and the saved answers (`version.txt`, `look.txt`, `mode.txt`).
- Stage everything first, switch last: download, verify, unzip, `codesign --verify`, then swap.
- Every mutation after the swap must be undoable or re-runnable. Settings calls are idempotent. `make_app` does `rm -rf "$OAPP"` then `osacompile`: build to `$OAPP.new`, then `mv`.
- `set -e` is suppressed inside `if` and `||` contexts in both zsh and bash, so keep explicit `|| die`.

## 3. Gatekeeper, quarantine, translocation (macOS 15, 26, 27)

- curl does not quarantine: TESTED here (`curl -o` of a release asset, `xattr -l` printed nothing, macOS 27.2.1). Apple DTS (developer forums thread 706442): "Most Unix-y tools don't quarantine their downloads, including curl and scp"; `tar`/`unzip` do not propagate quarantine, Archive Utility does. (H)
- Gatekeeper evaluates quarantined items at first launch. Eclectic Light (2026-08-11, tests in a macOS 26.x VM): an ad-hoc signed app NOT in quarantine "launched normally, without any warning dialog"; the same app IN quarantine was directed to the Trash (no run option) unless "Anywhere" was enabled. (H for the results; one author's VM tests.)
- Apple silicon needs every executable signed; ad-hoc is enough; a broken signature is fatal. So nothing may alter bundle contents after signing. Eclectic Light (2026-01-17): Apple has announced no change to ad-hoc signing or notarisation for macOS 27; this Mac runs macOS 27.2.1 and curl leaves no quarantine (TESTED for quarantine only; I did not launch an app). (M)
- macOS 15 Sequoia removed Control-click Open for software not signed correctly or notarized; the override is System Settings > Privacy & Security > Open Anyway, then Open (Apple developer news, Apple support 102445) (H). The button lasts about an hour after the blocked attempt and asks for an admin password in Sequoia and Tahoe (M, secondary sources). With the Eclectic result, a browser-downloaded ad-hoc zip may offer no override at all on 26: the curl line is the right distribution path, and "double-click install.command, right-click > Open" (`install.command:2`) may be dead on current macOS. (M; verify on a friend's Mac.)
- `xattr -dr com.apple.quarantine`: still removes the flag; Apple calls it a diagnostic and says the attribute is not API (DTS). Reports that `xattr -cr` "doesn't work" on 26.5.x concern a notarized app flagged as malware by XProtect, a different mechanism (GitHub WinDiskWriter#66, 2026-06/07) (M). Keep the installer's `xattr -dr` lines: harmless on curl files, rescue for the browser-zip path. Do not teach friends it as a reflex; security vendors flag the pattern.
- App Translocation applies only to quarantined apps launched in place; an app without the flag is never translocated, so `/Applications/Horizon.app` from the curl path runs from its real path (M, known behaviour, not re-tested).
- Homebrew dropped `--no-quarantine` (4.7) and casks failing Gatekeeper are being disabled from September 2026 (M, HN thread and a TomatoBar issue): the supported route for unsigned software is "no quarantine by construction".
- Real fix if the audience grows: Developer ID plus notarization ($99/year). Not needed now.

## 4. Testing approach

1. Static: `zsh -n install.sh dist/install.command dist/extras/start.sh`. ShellCheck does not support zsh (M); put logic in small functions in a sourceable file.
2. Spec: ShellSpec runs zsh natively (README: dash, bash, ksh, zsh; `shellspec --shell zsh`) (H). bats-core targets bash; a `bats-zsh` wrapper exists, I would not use it (M).
3. Local integration with no real install: throwaway `HOME`, fake app dir, stub CLI, fixture zip.
```zsh
T=$(mktemp -d); mkdir -p $T/home $T/Apps $T/bin
printf '%s\n' '#!/bin/zsh' 'echo "stub: $*" >> "$HM1_STUB_LOG"' \
  '[[ $1 == instance && $2 == --json ]] && echo '"'"'[{"id":"horizon","selected":true,"version":null}]'"'" 'exit 0' > $T/bin/horizon-launcher
chmod +x $T/bin/horizon-launcher
HOME=$T/home HM1_APP_DIR=$T/Apps HM1_CLI=$T/bin/horizon-launcher HM1_ZIP=$FIXTURE/Horizon-M1.zip \
  HM1_LOOK=2 HM1_MODE=1 HM1_STUB_LOG=$T/log zsh install.sh
```
   Cases: first install; re-install (byte-identical tree); update from an older version; forced failure after swap (rollback, recipe TESTED); two concurrent runs (second dies on the lock); low disk (override `free_kb`); bad checksum; kill -INT and kill -TERM mid-copy (no `.Horizon.app.new.*` left); non-writable app dir.
4. CI, the real thing: GitHub-hosted `macos-latest` is arm64 (standard row: 3 M1 cores, 7 GB RAM, 14 GB SSD); `macos-26` has been GA since 2026-02-26 and `macos-latest` moves from macOS 15 to 26 over 30 days from June 15, 2026 (H, GitHub docs/changelog). Runners are ephemeral, so running the installer for real into `/Applications` is safe there. Job: build a fixture zip (fake ad-hoc-signed Horizon.app, fake `game/` dirs), serve it with a local HTTP server, point `HM1_RELEASE_BASE` at it, run install, run again, run the update path, run the uninstaller, assert a clean tree. This exercises stock macOS `ditto`, `codesign`, `osascript`. It cannot run the game (no GPU), which is fine. Add a weekly job that follows the public one-liner against the real latest release and checks `shasum`, `codesign --verify --deep` and that no quarantine xattr exists; it catches a mis-published release.
5. Tart/UTM on the 8 GB M1: not recommended. Apple allows two macOS guests per Mac and clones need distinct machine IDs (Tart docs, Eclectic Light 2022) (H). A macOS guest wants about 4 GB RAM and 20+ GB disk against 8 GB RAM and 34 GB free here, so the host would swap, and the guest gets no real Metal GPU for the game (L, my estimate). For a final manual pass use a fresh macOS user account on this Mac (clean `$HOME`, no Xcode CLT: the case `osascript -l JavaScript` was chosen for) or a friend's Mac.

## 5. Profile isolation

### 5.1 What an instance isolates and shares (read from `launcher/src/instances.rs`, `backend.rs`, nightly-2026-11-08-fdc87ae)
Isolated per instance (H):
- Game folder: a new instance lives in `<game home>/instances/<slug>/` (`OWN = "instances"`); `apply()` sets the child's cwd and `HORIZON_HOME` to it (`instances.rs:683-688`), and `--game-dir` defaults to cwd ("saves, options.txt, packs, mods"). So worlds, `options.txt`, `horizon-graphics.txt`, resource and shader packs, mods and their configs, screenshots, `servers.dat`, logs and crash reports are all separate. `horizon-player.txt` (offline name) is per folder too.
- `instances.json` metadata (launcher data dir): name, icon, group, version pin, play time, launch hooks, Java settings (Java instances only).
- Version pin: `horizon-launcher instance version <inst> <tag>` ("latest" follows updates again). Play uses the instance's pin before the launcher's selected version (`resolve_version`, `instances.rs:272-284`). `horizon-launcher play --instance <name>` plays a chosen instance (CLI help).

Shared by all instances (launcher data dir `~/Library/Application Support/horizon-launcher`) (H):
- Installed builds `versions/<tag>/` with each build's prepared game files (`.local/horizon-client/26.3/...`): a second instance on the same tag needs no re-preparing and no extra GB.
- `settings.json`: `selected` version, `install_new_versions`, `prune_old_versions`, minecraft dir, and `instance` (the instance Play starts; global). `prune_old_versions` protects the selected version and every version an instance pins (`backend.rs:3064-3077`), so a pin is enough; the installer need not switch pruning and auto-install off for the whole launcher.
- `accounts.json` (Microsoft sign-in), cache, `minecraft/` (Mojang download), the launcher app, the prepared textures and sounds.
- Copied once, then independent: `options.txt` and `horizon-player.txt` go from the default home into a new empty instance (`PLAYER_FILES`, `create_in`); at each launch `follow_player` copies telemetry consent and the No-AI switch if the instance has none (`instances.rs:695-711`). `--copy <instance>` copies worlds, options and packs but skips `instances`, `ports`, `horizon-packs`, `logs`, `crash-reports`, `sessions`, `telemetry`, `mod-browser`, `.horizon-cache`, `server-terrain` (`NOT_COPIED`).
- `instance delete` sends the folder to the Trash and refuses the default instance. `instance export`/`import` (.mrpack or zip) never include logs, screenshots or account data.
- Feature-detect `"$CLI" instance --help >/dev/null` for friends on an old launcher. The installer updates the launcher app first, so this mostly guards the failure path.

Other launchers draw the same line (DeepWiki code reads, M; Prism's own data-layout wiki page was not retrievable):
- Prism: per-instance `<instance>/minecraft` (or `.minecraft`) holds saves, mods, resourcepacks, config, `options.txt`; shared are `assets/`, `libraries/`, `meta/`, `cache/java`, `accounts.json`, icons. Instance copy can exclude saves/options/resourcepacks/mods/config.
- Modrinth App: profiles under `profiles/`; shared runtime under `meta/{versions,libraries,assets,java_versions}`; opt-in "synced game options" mirrors selected `options.txt` settings across profiles.

### 5.2 Recommendation: install into a dedicated instance, "Horizon M1"
Reasons:
1. Today the installer edits the player's real `options.txt`, `horizon-graphics.txt`, `horizon-mods.txt`, `config/`, resource pack list and picked shader (`install.command:172-252`). That is the riskiest thing it does to a friend who already plays Horizon, and the reason `before.txt`, `added.txt`, `look.txt` and the uninstaller's "give back the player's setup" logic exist. With an instance all of that lands in `instances/horizon-m1/`; uninstall = `instance delete "Horizon M1"` (Trash) plus removing the build.
2. Worlds: a tuned 8 GB profile (render distance, 63 packs, shader) should not share saves with a normal profile by accident, and the friend's worlds are never touched.
3. Version pin: `instance version horizon-m1 <TAG>` replaces three global settings (`selected-version`, `install-new-versions off`, `prune-old-versions off`) and the "do not press Install on a newer release" warning: the default instance can follow upstream while M1 stays pinned. `play --instance horizon-m1` in `start.sh` and `play-offline.sh` makes the applet independent of the launcher's selected instance.
4. Offline name: `horizon-player.txt` is per instance, so the chosen name lands only in the M1 instance.
5. Prism, MultiMC and Modrinth all keep modded profiles separate; players expect it.

Costs and risks (M):
- `instance select` is global (`settings.instance`). Do not select M1; start it through `start.sh` (`play --instance`). A friend opening the launcher sees both instances in the sidebar.
- A new instance starts with a copy of the friend's `options.txt`. The installer must write its tuned values deliberately (today `add_file` refuses to overwrite, which is right for the default instance and wrong for a fresh one), either wholesale or merging only the keys that matter.
- Their existing worlds, mods and packs are not visible in M1. Document `instance create "x" --copy horizon` or the launcher's Import, and mention the disk cost of a copy.
- Existing M1 users live in the default instance. Migration: if `$M1DIR/version.txt` exists and no M1 instance does, create it with `--copy horizon`, leave the default instance as is, show one message. Never delete from the default instance.
- Pack and shader selection live in the instance's own `options.txt` and `horizon-graphics.txt`: point the `pack-order.json` merge (JXA block, `install.command:225-250`) and `add_file` at the instance home instead of `$GDIR`. Read that home from `horizon-launcher instance --json list` (the installer already parses `selected` and `version` from it) instead of guessing `instances/<slug>`.
- Not verified: behaviour of `instance create` when the name exists (code returns "There is already an instance called ..."), and whether `horizon-mods/` and `.horizon-mod-data` follow the instance cwd for all mods. Check both with scratch `HORIZON_HOME`/`HORIZON_LAUNCHER_HOME` before shipping.

## 6. Open items
- Not run: the installer, the swap on a real signed bundle, JXA `replaceItemAt` on `/Applications`. Recipes were tested on plain directories.
- No friend-Mac test of "browser zip + install.command" on macOS 26/27; Eclectic Light's VM result says blocked.
- `/releases/latest/download` has no published rate number; inference from GitHub docs plus missing rate-limit headers. Keep `--retry 3` and treat 403/429 as "try again later".
- Whether GitHub backfilled digests for pre-June-2025 assets: no official statement; moot once manifest or `.sha256` is used.

## Sources
- GitHub changelog, releases expose asset digests (2025-06-03): https://github.blog/changelog/2025-06-03-releases-now-expose-digests-for-release-assets/
- GitHub docs, REST rate limits: https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api
- GitHub docs, linking to releases: https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases
- zen-browser issue on missing digest: https://github.com/zen-browser/www/issues/801
- Apple developer forums, Resolving Trusted Execution Problems (curl/scp do not quarantine): https://developer.apple.com/forums/thread/706442
- Apple support, safely open apps (Open Anyway): https://support.apple.com/en-us/102445
- Apple developer news, runtime protection in macOS Sequoia (2024): https://developer.apple.com/news/?id=saqachfa
- Eclectic Light, how can you run code that hasn't been notarised (2026-08-11): https://eclecticlight.co/2026/08/11/how-can-you-run-code-that-hasnt-been-notarised/
- Eclectic Light, what's happening with code signing and future macOS (2026-01-17): https://eclecticlight.co/2026/01/17/whats-happening-with-code-signing-and-future-macos/
- Eclectic Light, how Apple limits VMs (2022): https://eclecticlight.co/2022/08/04/virtualisation-on-apple-silicon-macs-8-how-apple-limits-vms/
- WinDiskWriter issue 66 (xattr -cr on 26.5.x, 2026-06/07): https://github.com/TechUnRestricted/WinDiskWriter/issues/66
- Homebrew install.sh: https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh
- rustup-init.sh: https://sh.rustup.rs
- Apple xnu man page, exchangedata: https://opensource.apple.com/source/xnu/xnu-6153.61.1/bsd/man/man2/exchangedata.2.auto.html
- Apple docs, volumeSupportsSwapRenamingKey: https://developer.apple.com/documentation/foundation/urlresourcekey/volumesupportsswaprenamingkey
- Ollama updater (DeepWiki): https://deepwiki.com/ollama/ollama
- Prism Launcher (DeepWiki): https://deepwiki.com/PrismLauncher/PrismLauncher
- Modrinth code (DeepWiki): https://deepwiki.com/modrinth/code
- Sparkle 1.12.0 release notes: https://newreleases.io/project/github/sparkle-project/Sparkle/release/1.12.0
- GitHub changelog, macOS 26 GA for hosted runners (2026-02-26): https://github.blog/changelog/2026-02-26-macos-26-is-now-generally-available-for-github-hosted-runners/
- GitHub docs, hosted runner specs: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- GitHub changelog, upcoming image migrations (2026-05-14): https://github.blog/changelog/2026-05-14-github-actions-upcoming-image-migrations
- ShellSpec: https://github.com/shellspec/shellspec ; bats-core support matrix: https://bats-core.readthedocs.io/en/latest/support-matrix.html
- Tart: https://github.com/cirruslabs/tart
- Local source: ~/Developer/Tanush Coding/Horizon/outputs/horizon-src-nightly/nightly-2026-11-08-fdc87ae/launcher/src/instances.rs, backend.rs (lines 921, 2621, 3064)
