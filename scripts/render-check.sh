#!/usr/bin/env bash
# End-to-end check of `ez-md --render` on a release build.
#
#   scripts/render-check.sh
#
# Renders samples/tour.md with Dark and with samples/profiles/roomy.json
# against a throwaway config dir, then checks each PNG is written, its
# result says "rendered" and the exit code is 0; that a bad candidate exits 2
# with reasons; and that the config dir is byte for byte as it was. The
# window opens off-screen, unfocused and off the taskbar; no input is sent.
# Not part of scripts/check.sh: it needs a desktop session with OpenGL.
# Stops on the first failure.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --quiet
bin=target/release/ez-md
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
cfg="$tmp/config"
mkdir -p "$cfg/themes"
printf '{"base_size":18,"profile":"Night","profiles":{"Night":{"line_width":64}}}\n' > "$cfg/settings.json"
printf '{"name":"Harbor","base":"Dark","accent":"#5FB3B3"}\n' > "$cfg/themes/harbor.json"
sum() { (cd "$cfg" && find . -type f -print0 | sort -z | xargs -0 sha256sum); }
before="$(sum)"

# Waits until the result is no longer pending, then prints its state.
state() {
  local json=$1
  for _ in $(seq 1 120); do
    if [ -s "$json" ] && ! grep -q '"state": "pending"' "$json"; then break; fi
    sleep 0.5
  done
  sed -n 's/.*"state": "\([a-z_]*\)".*/\1/p' "$json" | head -n 1
}

render() {
  local out=$1; shift
  set +e
  EZ_MD_CONFIG_DIR="$cfg" "$bin" --render "$out" "$@"
  local code=$?
  set -e
  echo "$code"
}

for c in Dark samples/profiles/roomy.json; do
  out="$tmp/$(basename "$c" .json).png"
  code=$(render "$out" "$c" samples/tour.md)
  [ "$code" = 0 ] || { echo "render-check: $c exited $code" >&2; cat "$out.json" >&2 || true; exit 1; }
  [ "$(state "$out.json")" = rendered ] || { echo "render-check: $c not rendered" >&2; cat "$out.json" >&2; exit 1; }
  [ -s "$out" ] || { echo "render-check: $c wrote no image" >&2; exit 1; }
  echo "render-check: $c rendered ($(wc -c < "$out") bytes)"
done

printf '{"name":"Bad","zoom":2}\n' > "$tmp/bad.json"
code=$(render "$tmp/bad.png" "$tmp/bad.json" samples/tour.md)
[ "$code" = 2 ] || { echo "render-check: a bad candidate exited $code, not 2" >&2; exit 1; }
grep -q '"reasons": \[' "$tmp/bad.png.json" && grep -q 'cannot be compared' "$tmp/bad.png.json" \
  || { echo "render-check: a bad candidate has no reasons" >&2; exit 1; }
echo "render-check: a bad candidate is refused with reasons"

[ "$(sum)" = "$before" ] || { echo "render-check: the config dir changed" >&2; exit 1; }
echo "render-check: the config dir is unchanged"
