#!/bin/sh
# Inputs from 43b28ae3997c92295a82bad00c787325694c57c1. Run from the host root.
set -eu
case "$(/usr/bin/uname -sm)" in
    'Linux x86_64') platform=linux; library=so ;;
    'Darwin arm64') platform=darwin; library=dylib ;;
    *) echo 'Unsupported native host platform' >&2; exit 1 ;;
esac
case ${1-} in
    all|checks|policy|archive|pr) group=$1 ;;
    *) echo 'Usage: native.sh all|checks|policy|archive|pr' >&2; exit 2 ;;
esac
ci=.chrono-harness/ci
state=$PWD/.chrono-harness/state/native
platform_root=$state/$platform
export CARGO_TARGET_DIR=$state/target
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo$(printf '\037')--remap-path-prefix=$PWD=/example"
shasum -a 256 -c "$ci/native-inputs.sha256"
mkdir -p "$platform_root"

build_native() {
    package=$1
    shift
    set -- build --locked --release --manifest-path "$ci/$package/Cargo.toml" "$@"
    if [ "$group" = checks ]; then
        .chrono-harness/bin/cargo --config 'build.rustc=".chrono-harness/bin/rustc"' "$@"
    else
        rustup run 1.100.1 cargo "$@"
    fi
}

publish_native() {
    staged=$(mktemp "$out/$2.XXXXXXXX")
    trap 'rm -f "$staged"' EXIT
    install -m 755 "$1" "$staged"
    mv "$staged" "$out/$2"
    trap - EXIT
    (cd "$out" && shasum -a 256 "$2")
}

case $group in
    all|checks|policy)
        out=$platform_root/policy
        mkdir -p "$out"
        build_native host-policy --lib
        publish_native "$CARGO_TARGET_DIR/release/libhost_policy.$library" host_policy.abi3.so
        ;;
esac
case $group in
    all|checks)
        out=$platform_root/checks
        mkdir -p "$out"
        build_native install-check --lib --bin installer-test-command
        publish_native "$CARGO_TARGET_DIR/release/libinstall_check.$library" install_check.abi3.so
        mkdir -p "$out/install-check/$platform"
        publish_native "$CARGO_TARGET_DIR/release/installer-test-command" "install-check/$platform/installer-test-command"
        ;;
esac
case $group in
    all|checks|archive)
        out=$platform_root/archive
        mkdir -p "$out"
        build_native archive-context --lib --features python
        publish_native "$CARGO_TARGET_DIR/release/libarchive_context_host.$library" archive_context_host.abi3.so
        ;;
esac
case $group in
    all|pr)
        out=$platform_root/pr
        mkdir -p "$out"
        if [ "$platform" = linux ]; then
            export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
            build_native pr-adoption --bin example-pr-adoption --target x86_64-unknown-linux-musl
            binary=$CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release/example-pr-adoption
        else
            build_native pr-adoption --bin example-pr-adoption
            binary=$CARGO_TARGET_DIR/release/example-pr-adoption
        fi
        publish_native "$binary" example-pr-adoption
        ;;
esac
