#!/usr/bin/env bash
# Packages a release build for one Windows architecture:
#   scripts/package-windows.sh <target> <arch> <version>
#   e.g. scripts/package-windows.sh x86_64-pc-windows-msvc x64 0.1.0
# Reads $CARGO_TARGET_DIR/<target>/release/ez-md.exe (default target/), checks
# it does not need the Visual C++ runtime, then writes
# dist/ez-md-<version>-windows-<arch>.zip (ez-md.exe, LICENSE, README.md) and
# its .sha256, and verifies both before it exits.
set -euo pipefail
cd "$(dirname "$0")/.."

[ $# -eq 3 ] || { echo "usage: scripts/package-windows.sh <target> <arch> <version>" >&2; exit 2; }
target=$1 arch=$2 version=$3
[[ $arch =~ ^(x64|arm64)$ ]] || { echo "arch must be x64 or arm64, got '$arch'" >&2; exit 2; }
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "version must be N.N.N, got '$version'" >&2; exit 2; }

exe="${CARGO_TARGET_DIR:-target}/$target/release/ez-md.exe"
[ -f "$exe" ] || { echo "no build at $exe" >&2; exit 1; }

# An imported DLL is named in plain ASCII in the import table, so a byte search
# finds it on any runner without dumpbin or LLVM; KERNEL32 proves the search works.
grep -aqi 'kernel32\.dll' "$exe" || { echo "$exe: no KERNEL32.dll found, the import check cannot be trusted" >&2; exit 1; }
if grep -aqi 'vcruntime140\.dll' "$exe"; then
  echo "$exe imports VCRUNTIME140.dll; build with RUSTFLAGS=\"-C target-feature=+crt-static\"" >&2
  exit 1
fi

command -v 7z >/dev/null || PATH="$PATH:/c/Program Files/7-Zip"
name="ez-md-$version-windows-$arch.zip"
stage="dist/stage-$arch"
rm -rf "$stage" "dist/$name" "dist/$name.sha256"
mkdir -p "$stage"
cp "$exe" LICENSE README.md "$stage/"
(cd "$stage" && 7z a -tzip -bso0 -bsp0 "../$name" ez-md.exe LICENSE README.md)
# One "<hash>  <file>" line; Git Bash sha256sum would mark the file "*binary".
(cd dist && printf '%s  %s\n' "$(sha256sum < "$name" | cut -d" " -f1)" "$name" > "$name.sha256")

# Self-check: the hash matches and the zip holds exactly the three files.
(cd dist && sha256sum -c "$name.sha256")
# 7-Zip, not unzip: the Windows runners ship 7z and no unzip.
listed=$(7z l -ba -slt "dist/$name" | sed -n "s/^Path = //p" | tr -d "\r" | LC_ALL=C sort | tr '\n' ' ')
[ "$listed" = "LICENSE README.md ez-md.exe " ] || { echo "dist/$name holds: $listed" >&2; exit 1; }
cmp -s "$exe" <(7z e -so "dist/$name" ez-md.exe) || { echo "dist/$name: ez-md.exe differs from $exe" >&2; exit 1; }
echo "dist/$name $(wc -c < "dist/$name") bytes, exe $(wc -c < "$exe") bytes"
