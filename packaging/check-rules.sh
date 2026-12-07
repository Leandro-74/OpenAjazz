#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
rule="$script_dir/70-openjazz.rules"

if [[ ! -f "$rule" ]]; then
    echo "error: missing $rule" >&2
    exit 1
fi

prefix="$(basename "$rule" | cut -d- -f1)"
if ((10#$prefix >= 73)); then
    echo "error: the udev rule must sort before 73-seat-late.rules so the uaccess builtin sees the tag" >&2
    exit 1
fi

if ! grep -q 'TAG+="uaccess"' "$rule"; then
    echo "error: the udev rule does not grant uaccess" >&2
    exit 1
fi

echo "udev rule ordering and uaccess tag are valid"
