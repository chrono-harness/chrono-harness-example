#!/usr/bin/env bash
set -euo pipefail
case "$(/usr/bin/uname -sm)" in
  'Linux x86_64') platform=linux-x86_64; expected=43d154b871ab0f4a9e33fa2b1d42996ad99c6b2b9bce82956deebb8465dd17c2 ;;
  'Darwin arm64') platform=macos-aarch64; expected=98f11a496c58e54501cc383270a75a06de45d5eb0c6e189cfdd313e770d627cd ;;
  *) echo 'Unsupported runner platform' >&2; exit 1 ;;
esac
case $0 in */*) directory=${0%/*} ;; *) directory=. ;; esac
program=$directory/pr-adoption/$platform/example-pr-adoption
digest=$(/usr/bin/shasum -a 256 < "$program")
[[ ${digest%% *} == "$expected" ]] || { echo 'Invalid PR adoption executable checksum' >&2; exit 1; }
exec "$program" "$0" "$@"
