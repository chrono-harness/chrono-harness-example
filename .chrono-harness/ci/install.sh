#!/bin/sh
set -eu
case $(/usr/bin/uname -s)-$(/usr/bin/uname -m) in
    Linux-x86_64) seed=chrono-host-bootstrap-linux-x86_64 ;;
    Darwin-arm64) seed=chrono-host-bootstrap-macos-aarch64 ;;
    *) echo 'Unsupported runner platform' >&2; exit 1 ;;
esac
directory=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec "$directory/seed/$seed" ci-install-batch-v1 "$directory/batch-install.json" "$@"
