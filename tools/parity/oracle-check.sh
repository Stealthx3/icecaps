#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# oracle-check.sh — checks the expected answers in parity/expected/ against edid-decode, for every
# field edid-decode prints: manufacturer, product, name, EDID version, extension count, checksums,
# SADs (format, channels, rates, LPCM depths, bit rate), speaker allocation, HDMI physical address,
# TMDS limit and latencies, HDMI Forum version, TMDS rate, SCDC and FRL. Lab guest only (needs
# edid-decode: scripts/provision.sh). Exit 1 on any mismatch.
set -euo pipefail
cd "$(dirname "$0")/../.."
command -v edid-decode >/dev/null || { echo "oracle-check: edid-decode is not installed" >&2; exit 2; }
python3 -I tools/parity/oracle_check.py
