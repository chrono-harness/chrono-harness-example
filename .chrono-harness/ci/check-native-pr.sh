#!/bin/sh
# Acceptance of the installed launcher. Only fixture commands enter its PATH.
set -eu
case $(/usr/bin/uname -sm) in
    'Linux x86_64') platform=linux ;;
    'Darwin arm64') platform=darwin ;;
    *) exit 1 ;;
esac
state=$PWD/.chrono-harness/state/native
launcher=$PWD/.chrono-harness/ci/pr-adoption.sh
test -x "$state/$platform/pr/example-pr-adoption"
mock=$state/target/debug/adoption-test-command
test -x "$mock"
work=$(mktemp -d "$state/accept.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
for scenario in missing-mkdir nonempty-root replaced-root normal; do
    root=$work/$scenario
    bin=$root/bin
    mkdir -p "$bin"
    for cmd in mise shasum git gh jq release sqlite3 mktemp mkdir unlink rmdir; do
        if [ "$scenario" = missing-mkdir ] && [ "$cmd" = mkdir ]; then continue; fi
        ln -s "$mock" "$bin/$cmd"
    done
    rc=0
    env -i PATH="$bin" ADOPTION_CASE="$root" SCENARIO="$scenario" \
        RUNNER_OS=Linux RUNNER_ARCH=X64 GITHUB_SHA=candidate GITHUB_EVENT_NAME=pull_request \
        GITHUB_EVENT_PATH=event.json GITHUB_REPOSITORY=example/host \
        /bin/bash "$launcher" > "$root/stdout" 2> "$root/stderr" || rc=$?
    cat "$root/stderr"
    printf '%s exit %s\n' "$scenario" "$rc"
    case $scenario in
        missing-mkdir)
            test "$rc" = 127
            grep -F 'line 93: mkdir: command not found' "$root/stderr"
            test ! -e "$root/temp"
            ;;
        nonempty-root)
            test "$rc" = 22
            test "$(cat "$root/temp/keep")" = untouched
            ;;
        replaced-root)
            test "$rc" = 21
            test -d "$root/original"
            test -d "$root/temp"
            ;;
        normal)
            test "$rc" = 0
            test ! -e "$root/temp"
            grep -F 'Reading pull_request run 82' "$root/stdout"
            continue
            ;;
    esac
    test -s "$root/calls"
    if grep -E '^(sqlite3|rmdir) ' "$root/calls"; then exit 1; fi
done

# Isolate missing and invalid installations from the verified program.
mkdir -p "$work/ci"
cp "$launcher" "$work/ci/pr-adoption.sh"
for group in absent empty; do
    if [ "$group" = empty ]; then mkdir -p "$work/state/native/$platform/pr"; fi
    rc=0
    env -i PATH="$bin" ADOPTION_CASE="$work" SCENARIO=normal \
        /bin/bash "$work/ci/pr-adoption.sh" 2> "$work/rejection" || rc=$?
    test "$rc" = 1
    grep -Fx 'Missing PR adoption program. Run sh .chrono-harness/ci/native.sh pr' "$work/rejection"
    test ! -e "$work/calls"
    test ! -e "$work/temp"
done
printf 'wrong bytes\n' > "$work/state/native/$platform/pr/example-pr-adoption"
rc=0
/bin/bash "$work/ci/pr-adoption.sh" 2> "$work/rejection" || rc=$?
test "$rc" = 1
grep -Fx 'Invalid PR adoption executable checksum' "$work/rejection"
echo 'checksum rejection passed'
