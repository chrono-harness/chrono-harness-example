#!/usr/bin/env bash
set -euo pipefail
case "$(/usr/bin/uname -sm)" in
  'Linux x86_64') platform=linux-x86_64; expected=0fca8c7ee222402392faccd37ae6a58fb660014b7f09df38d46fdab8b9a9b212 ;;
  'Darwin arm64') platform=macos-aarch64; expected=695a2fa6949dc33a64e76df83b0f0b6014c5c6515c9912e259958f4b5173c887 ;;
  *) echo 'Unsupported runner platform' >&2; exit 1 ;;
esac
case $0 in */*) directory=${0%/*} ;; *) directory=. ;; esac
program=$directory/pr-adoption/$platform/example-pr-adoption
digest=$(/usr/bin/shasum -a 256 < "$program")
[[ ${digest%% *} == "$expected" ]] || { echo 'Invalid PR adoption executable checksum' >&2; exit 1; }
exec "$program" "$0" "$@"
