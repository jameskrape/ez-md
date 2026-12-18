#!/usr/bin/env bash
# Live-mode benchmark: frame time (egui pass plus tessellation, no window) while
# typing a mix of text and markers mid-file, Source against Live, up to the
# Live cap; then the frames of opening a fence at the top; then Read's
# fallback renderer on about 1 MB. One test at a time.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --release --locked bench_ -- --ignored --nocapture --test-threads=1 2>&1 | grep -E 'read fallback|lines|parts|idle|fence|setup page|spacing|bubble|test result'
