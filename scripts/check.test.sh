#!/usr/bin/env bash
# Self-test for the public-facing rules in scripts/check.sh: narration, docs codes, media
# and the draft-only release rule. Builds a throwaway git repo, plants one violation per
# rule and asserts the gate names each file:line without printing the matched text.
# Every planted string is built by concatenation so no literal match sits in this file.
set -u
SRC="$(cd "$(dirname "$0")/.." && pwd)/scripts/check.sh"
T="$(mktemp -d)" || exit 1
trap 'rm -rf "$T"' EXIT
fails=0
# The pre-push hook exports the ranges it pushes; the planted repo must not inherit them.
unset PUSH_REVS
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
has() { case "$OUT" in *"$2"*) ok "$1" ;; *) bad "$1 (missing: $2)" ;; esac; }
lacks() { case "$OUT" in *"$2"*) bad "$1" ;; *) ok "$1" ;; esac; }
gate() { OUT="$(cd "$T/repo" && bash scripts/check.sh "$@" 2>&1)"; }

mkdir -p "$T/repo/scripts" "$T/repo/docs/images" "$T/repo/src"
cp "$SRC" "$T/repo/scripts/check.sh"
cd "$T/repo" || exit 1
git init -q . && git config user.email t@example.com && git config user.name t
git config commit.gpgsign false && git config core.autocrlf false

O="own""er"
NARR=(
  "ask th""e $O first"
  "the $O""'s call"
  "fixed ($O"", today)"
  "${O^}"", 2026-12-07: wants it"
  "after the drive"" test"
  "${O^}"": wants line numbers off"
  "$O"" asked for this"
  "Per $O"" request we changed it"
  "per the"" $O"
  "zorb""lax was here"
)
# Technical uses of the word stay legal.
CLEAN=(
  "the ${O}""ship of the file moves"
  "the file $O""'s permissions"
  "the ${O}""s of the repo"
  "its $O""'s alone"
)
# Private names live in an untracked local rules file, never in the tracked gate.
printf '# comment\nmade-up private name|zorb''lax\n' > scripts/narration.local.txt
printf '%s\n' "${NARR[@]}" "${CLEAN[@]}" > notes.txt
printf '# Doc\nok line\nper R''-Q28 here\nafter review'' 5\nin round'' 3\n' > docs/page.md
mkdir -p docs/guide docs/research
printf 'see R''-Q28\n' > docs/guide/page.md
printf 'see R''-Q28\n' > docs/NEW.MD
printf 'see R''-Q28\n' > SECURITY.md
printf 'see R''-Q28\n' > docs/research/notes.md
printf '// R''-Q28: review'' 5, round'' 3 stay legal in code\n' > src/a.rs
printf '# ez-md\n' > README.md
git add -A

# Narration: every line is named, the text never printed; staged mode catches it too.
gate --staged
has "staged mode runs the narration check" "FAIL no internal notes in tracked text"
gate --fast
has "fast mode fails the narration check" "FAIL no internal notes in tracked text"
for i in "${!NARR[@]}"; do has "narration line $((i + 1)) flagged" "notes.txt:$((i + 1)):"; done
lacks "matched text is never printed" "ask th""e $O"
for n in 3 4 5; do has "docs/page.md:$n flagged" "docs/page.md:$n:"; done
lacks "docs/page.md:2 clean" "docs/page.md:2:"
for i in "${!CLEAN[@]}"; do lacks "technical line $((i + 1)) clean" "notes.txt:$((${#NARR[@]} + i + 1)):"; done
has "nested docs page flagged" "docs/guide/page.md:1:"
has "upper-case docs page flagged" "docs/NEW.MD:1:"
has "SECURITY.md flagged" "SECURITY.md:1:"
lacks "docs/research stays exempt" "docs/research/notes.md"
lacks "codes in code comments stay legal" "src/a.rs"

# The allow marker exempts a line.
sed -i 's/$/ safety-scan: allow/' notes.txt
git rm -q --cached docs/page.md docs/guide/page.md docs/NEW.MD SECURITY.md
rm docs/page.md docs/guide/page.md docs/NEW.MD SECURITY.md
git add -A
gate --fast
has "allow marker clears the narration check" "PASS no internal notes in tracked text"

# Media: 2 MB cap, no LFS, no video under docs/.
head -c $((2 * 1024 * 1024 + 1)) /dev/zero > docs/images/big.png
head -c 1000 /dev/zero > docs/images/small.png
# Not *.png: an installed git-lfs would store the big image above as a small pointer.
printf '*.bin filter''=lfs diff=lfs\n' > .gitattributes
printf 'x' > docs/demo.mp4
git add -A
gate --staged
has "media check fails" "FAIL public media is small and in git"
has "big image flagged" "docs/images/big.png:"
lacks "small image passes" "docs/images/small.png"
has "LFS line flagged" ".gitattributes:1:"
has "video flagged" "docs/demo.mp4:"
git rm -q --cached docs/images/big.png .gitattributes docs/demo.mp4
rm docs/images/big.png .gitattributes docs/demo.mp4
gate --staged
has "media check passes when clean" "PASS public media is small and in git"

# Draft-only release workflow and README asset names.
gate --fast
has "release rule passes with no workflow" "PASS releases stay drafts"
mkdir -p .github/workflows
W=.github/workflows/release.yml
printf 'run: gh release create v1 --draft\n' > "$W"
printf '# ez-md\nGet ez-md-0.1.0-windows-x64.zip or ez-md-<version>-windows-arm64.zip\n' > README.md
git add -A
gate --fast
has "release rule passes with --draft" "PASS releases stay drafts"
printf 'run: gh release create v1\n' > "$W"; git add -A; gate --fast
has "release without --draft fails" "FAIL releases stay drafts"
printf 'run: gh release create v1 --draft''=false\n' > "$W"; git add -A; gate --fast
has "release with --draft=false fails" "FAIL releases stay drafts"
printf 'run: gh release create v1 --draft\nrun: gh release ''edit v1\n' > "$W"; git add -A; gate --fast
has "release edit fails" "FAIL releases stay drafts"
printf 'run: gh release create v1 --draft\nrun: gh release create v1 --title x\n' > "$W"; git add -A; gate --fast
has "a second create without --draft fails" "$W:2:"
printf 'run: gh release create v1 --draft\nrun: gh api -X PATCH repos/o/r/releases/1 -F draft''=false\n' > "$W"
git add -A; gate --fast
has "a release API call fails" "$W:2:"
printf 'run: gh release create v1 --draft\n' > "$W"
printf 'uses: softprops/action-gh-release@v2\nwith:\n  draft'': false\n' > .github/workflows/other.yml
git add -A; gate --fast
has "a release action in another workflow fails" "other.yml:1:"
has "draft false in another workflow fails" "other.yml:3:"
printf 'run: gh release ''edit v1\n' > .github/workflows/other.yml; git add -A; gate --fast
has "release edit in another workflow fails" "other.yml:1:"
git rm -q --cached .github/workflows/other.yml && rm .github/workflows/other.yml
printf '# ez-md\nGet ez-md-latest-win.zip\n' > README.md
git add -A; gate --fast
has "bad README asset name fails" "README.md:2:"
has "bad README asset name fails the rule" "FAIL releases stay drafts"

# A dark-mode <source srcset> image must be tracked like any <img src>.
printf '# ez-md\n<picture><source media="(prefers-color-scheme: dark)" srcset="docs/dark.webp"><img src="docs/light.webp"></picture>\n' > README.md
mkdir -p docs && printf x > docs/light.webp && git add -A; gate --fast
has "an untracked srcset image fails" "untracked file: docs/dark.webp"
printf x > docs/dark.webp && git add -A; gate --fast
lacks "a tracked srcset image passes" "untracked file: docs/dark.webp"

# Commit messages since the upstream go through the narration rules.
printf '# ez-md\n' > README.md
git add -A && git commit -q -m base
git update-ref refs/remotes/origin/main HEAD
# pre-push hands check.sh the pushed ranges; a branch other than HEAD is scanned too.
git checkout -q -b feature
git commit -q --allow-empty -m "per th""e $O"
git checkout -q -
gate --fast
has "HEAD has no unpushed narration" "PASS no internal notes in commit messages"
PUSH_REVS="origin/main..feature" gate --fast
has "a pushed branch other than HEAD is scanned" "FAIL no internal notes in commit messages"
PUSH_REVS="" gate --fast
has "a push of deletions only scans nothing" "PASS no internal notes in commit messages"
git commit -q --allow-empty -m "per th""e $O"
gate --fast
has "commit message flagged" "commit message"
has "commit message check fails" "FAIL no internal notes in commit messages"
lacks "commit message text never printed" "per th""e $O"

[ "$fails" -eq 0 ] && { echo "check.test: all passed"; exit 0; }
echo "check.test: $fails FAILED"; exit 1
