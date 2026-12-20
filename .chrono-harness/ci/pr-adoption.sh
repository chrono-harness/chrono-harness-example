#!/usr/bin/env bash
set -euo pipefail
case "$(/usr/bin/uname -sm)" in
  'Linux x86_64') platform=linux-x86_64; native=linux; expected=43d154b871ab0f4a9e33fa2b1d42996ad99c6b2b9bce82956deebb8465dd17c2 ;;
  'Darwin arm64') platform=macos-aarch64; native=darwin; expected=98f11a496c58e54501cc383270a75a06de45d5eb0c6e189cfdd313e770d627cd ;;
  *) echo 'Unsupported runner platform' >&2; exit 1 ;;
esac
case $0 in */*) directory=${0%/*} ;; *) directory=. ;; esac
program=$directory/pr-adoption/$platform/example-pr-adoption
managed=$directory/../state/native/$native/pr
allowed=("$expected")
if [[ -d $managed ]]; then
  program=$managed/example-pr-adoption
  case $native in
    linux) allowed=(d447cbe54252254244c330364d8cd00795d8f7aa25641280463d11c92495e54e) ;;
    darwin)
      # macOS 15 runner and macOS 27 developer build from the same locked inputs.
      allowed=(e7a4339ae9f54980a5504b8c34e61cd21b777de81742338b72440d4f986f5bad
               25747516a0eeb4e3862659570784880d783dcd37634a27748699b79080cdb1c1)
      ;;
  esac
fi
digest=$(/usr/bin/shasum -a 256 < "$program")
for expected in "${allowed[@]}"; do
  if [[ ${digest%% *} == "$expected" ]]; then
    exec "$program" "$0" "$@"
  fi
done
echo 'Invalid PR adoption executable checksum' >&2
exit 1
