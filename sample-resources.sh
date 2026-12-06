#!/bin/bash
# sample-resources.sh — JANITOR resource time-series sampler (§9).
# Appends ONE JSON line to resource-series.jsonl beside this script.
# Deterministic, local-only: df -B1, free -b, /proc/loadavg. No thresholds,
# no decisions — measurement only. Safe to run from cron/eventd later, but
# no scheduler is installed by this script (scheduling needs operator word).
set -eu
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SERIES="$DIR/resource-series.jsonl"
MOUNT="/home/hatch"

ts="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

# Filesystem bytes (df -B1: total, used, available on the target mount)
read -r fs_total fs_used fs_avail <<<"$(df -B1 --output=size,used,avail "$MOUNT" | tail -1)"

# Memory bytes (free -b): Mem available; Swap used
read -r ram_total ram_avail <<<"$(free -b | awk '/^Mem:/{print $2, $7}')"
swap_used="$(free -b | awk '/^Swap:/{print $3}')"

load1="$(awk '{print $1}' /proc/loadavg)"

printf '{"ts_utc":"%s","fs_total":%s,"fs_used":%s,"fs_avail":%s,"ram_total":%s,"ram_avail":%s,"swap_used":%s,"load1":%s}\n' \
  "$ts" "$fs_total" "$fs_used" "$fs_avail" "$ram_total" "$ram_avail" "$swap_used" "$load1" >> "$SERIES"
