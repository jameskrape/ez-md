#!/usr/bin/env bash
# Live-mode benchmark: frame time (egui pass plus tessellation, no window) while
# typing a mix of text and markers mid-file, Source against Live, up to the
# Live cap; then the frames of opening a fence at the top; then Read's
# fallback renderer on about 1 MB. One test at a time.
set -euo pipefail
cd "$(dirname "$0")/.."
log="$(mktemp)"
trap 'rm -f "$log"' EXIT
if ! cargo test --release --locked bench_ -- --ignored --nocapture --test-threads=1 >"$log" 2>&1; then
  tail -n 40 "$log" >&2
  echo "bench-live: cargo test failed" >&2
  exit 1
fi
# A filter that matches no bench test still exits 0, so require the figures.
grep -E 'read fallback|lines|parts|idle|fence|setup page|spacing|bubble' "$log" || {
  tail -n 20 "$log" >&2
  echo "bench-live: no benchmark output" >&2
  exit 1
}
grep -E 'test result' "$log"
