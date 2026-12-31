#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# scan-archive.sh ARCHIVE — the PII scan of a built archive (preview.yml and release.yml): the unpacked
# files and every string in the two binaries. Build paths in the binaries are the usual leak. The
# scanner skips text files over 5 MB with only a warning, so the strings are split into smaller files
# and a skipped file fails; it also accepts generic user names such as a CI runner's, so home
# directories are checked on their own. Needs Node (scripts/pii-scan.mjs) and binutils.
set -euo pipefail
archive="$(realpath "${1:?usage: scan-archive.sh ARCHIVE}")"
cd "$(dirname "$0")/.."
d="$(mktemp -d)"; mkdir "$d/strings"
tar -C "$d" -xzf "$archive"
for f in "$d"/*/bin/icecaps "$d"/*/lib/libicecaps.so.1; do
  strings -n 6 "$f" | sort -u | split -C 2m --additional-suffix=.txt - "$d/strings/$(basename "$f")."
done
echo "scan-archive: $(find "$d" -type f | wc -l) files, $(cat "$d"/strings/*.txt | wc -l) strings"
if grep -n -o -E '(/home/|/root/|/Users/)[^ ]*' "$d"/strings/*.txt > "$d.homes"; then
  head "$d.homes"; echo "scan-archive: a home directory is in the binaries" >&2; exit 1
fi
node scripts/pii-scan.mjs scan "$d" | tee "$d.log"
if grep -q 'not scanned' "$d.log"; then echo "scan-archive: the scan skipped a file" >&2; exit 1; fi
