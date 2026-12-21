#!/usr/bin/env bash
set -euo pipefail
case "$(/usr/bin/uname -sm)" in
  'Linux x86_64')
    native=linux
    allowed=(d447cbe54252254244c330364d8cd00795d8f7aa25641280463d11c92495e54e)
    ;;
  'Darwin arm64')
    native=darwin
    # macOS 15 runner and macOS 27 developer build from the same locked inputs.
    allowed=(e7a4339ae9f54980a5504b8c34e61cd21b777de81742338b72440d4f986f5bad
             440566b61eba6cdfb8c3fdcd2794576a971357b257ab77a8e3f0831de490e236)
    ;;
  *) echo 'Unsupported runner platform' >&2; exit 1 ;;
esac
case $0 in */*) directory=${0%/*} ;; *) directory=. ;; esac
program=$directory/../state/native/$native/pr/example-pr-adoption
if [[ ! -f $program ]]; then
  echo 'Missing PR adoption program. Run sh .chrono-harness/ci/native.sh pr' >&2
  exit 1
fi
digest=$(/usr/bin/shasum -a 256 < "$program")
for expected in "${allowed[@]}"; do
  if [[ ${digest%% *} == "$expected" ]]; then
    exec "$program" "$0" "$@"
  fi
done
echo 'Invalid PR adoption executable checksum' >&2
exit 1
