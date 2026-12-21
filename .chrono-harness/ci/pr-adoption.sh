#!/usr/bin/env bash
set -euo pipefail
case "$(/usr/bin/uname -sm)" in
  'Linux x86_64')
    native=linux
    allowed=(90f53f71f92b6354527ebc3c49273fe53f65f1dfa6134288a886cfe147357bfa)
    ;;
  'Darwin arm64')
    native=darwin
    # macOS 15 runner and macOS 27 developer build from the same locked inputs.
    allowed=(437c58c8aec34f2b9446fd16ae375bc781289bac3cfb5abb338493b73f10e7b5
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
