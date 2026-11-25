#!/bin/zsh
# Publish a Horizon M1 build as a new GitHub release (tag m1-<short>, e.g. m1-daily7-fix3).
# Usage: zsh dist/release.sh [--dry-run] [TAG]   (default TAG: the launcher's selected version)
# Builds the zip with package.sh, writes the notes from dist/RELEASE.md + the CHANGELOG.md section of this
# build, shows the gh command and runs it only after you type y. --dry-run stops before anything is uploaded.
# The assets keep the same names in every release, so releases/latest/download/<name> always points at the
# newest build (install.sh and the Horizon M1 app's update check rely on that).
set -eu
D="${0:A:h}"; R="${D:h}"; OUT="$D/out"
DRY=0; [[ "${1:-}" == --dry-run ]] && { DRY=1; shift; }
L="$HOME/Library/Application Support/horizon-launcher"
TAG="${1:-$(/usr/bin/python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))["selected"])' "$L/settings.json")}"
SHORT="${${TAG##*-m1-}%-*}"
REL="m1-$SHORT"
die() { print -u2 "release: $*"; exit 1; }

# The installer and install.sh that players download come from main: publish only what is committed and pushed.
if (( ! DRY )); then
  [[ -z "$(git -C "$R" status --porcelain)" ]] || die "commit your changes first"
  git -C "$R" fetch -q origin main
  [[ "$(git -C "$R" rev-parse HEAD)" == "$(git -C "$R" rev-parse origin/main)" ]] || die "push main first (HEAD != origin/main)"
  gh release view "$REL" -R tm-droid/horizon-m1 >/dev/null 2>&1 && die "release $REL already exists"
fi

# This build's changelog section: from "## <short>" up to the next "## ".
CHANGES=$(awk -v h="## $SHORT" '$0 == h {on=1; next} on && /^## / {exit} on' "$R/CHANGELOG.md")
[[ -n "${CHANGES//[[:space:]]/}" ]] || die "CHANGELOG.md has no '## $SHORT' section"

zsh "$D/package.sh" "$TAG"
SHA=$(awk '{print $1}' "$OUT/Horizon-M1.zip.sha256")
NOTES="$OUT/release-notes.md"
/usr/bin/python3 - "$D/RELEASE.md" "$NOTES" "$SHORT" "$TAG" "$SHA" "$CHANGES" <<'PY'
import sys
src, dst, short, tag, sha, changes = sys.argv[1:]
t = open(src).read()
for k, v in (("__SHORT__", short), ("__TAG__", tag), ("__SHA__", sha), ("__CHANGES__", changes.strip())):
    t = t.replace(k, v)
open(dst, "w").write(t)
PY

REPO=tm-droid/horizon-m1
ASSETS=("$OUT/Horizon-M1.zip" "$OUT/Horizon-M1.zip.sha256" "$OUT/horizon-m1.json")
# A draft is invisible to releases/latest, so a failed upload never leaves players with a release without its zip.
CMD=(gh release create "$REL" "${ASSETS[@]}" -R $REPO --draft --title "Horizon M1 $SHORT" --notes-file "$NOTES")
print "\nNotes: $NOTES\nCommand: ${(q)CMD}\nThen: download every asset, compare SHA-256, and only then publish it as the latest release."
(( DRY )) && { print "dry run: nothing uploaded"; exit 0; }
print -n "Publish $REL now? Type y: "; read -r a
[[ "$a" == y ]] || { print "Not published."; exit 0; }
"${CMD[@]}" || die "upload failed; a draft may be left: gh release delete $REL -R $REPO --cleanup-tag"
RID=$(gh api "repos/$REPO/releases" --paginate --jq ".[] | select(.tag_name == \"$REL\" and .draft) | .id" | head -1)
[[ -n "$RID" ]] || die "draft $REL not found after upload"
# Download each uploaded asset back (drafts are only reachable through the API) and compare SHA-256 with the local file.
CHK=$(mktemp -d); trap 'rm -rf "$CHK"' EXIT
for f in "${ASSETS[@]}"; do
  AID=$(gh api "repos/$REPO/releases/$RID" --jq ".assets[] | select(.name == \"${f:t}\") | .id")
  [[ -n "$AID" ]] || die "asset ${f:t} missing from the draft (left as a draft: gh release delete $REL -R $REPO --cleanup-tag)"
  gh api -H "Accept: application/octet-stream" "repos/$REPO/releases/assets/$AID" > "$CHK/${f:t}" || die "could not download ${f:t} back"
  [[ "$(shasum -a 256 < "$CHK/${f:t}")" == "$(shasum -a 256 < "$f")" ]] \
    || die "${f:t} differs from what was uploaded; the release stays a draft (gh release delete $REL -R $REPO --cleanup-tag)"
  print "verified ${f:t}"
done
gh api -X PATCH "repos/$REPO/releases/$RID" -F draft=false -f make_latest=true >/dev/null || die "could not publish the draft $REL"
# Check what players will get: the latest manifest must name this build (the CDN can lag a little).
for i in {1..10}; do
  curl -fsSL https://github.com/$REPO/releases/latest/download/horizon-m1.json | grep -q "\"$TAG\"" \
    && { print "OK: latest release is $REL"; exit 0; }
  sleep 3
done
print -u2 "warning: releases/latest does not serve $TAG yet"
