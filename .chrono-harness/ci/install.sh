#!/bin/sh
set -eu

# Manager and platform rows from chrono-host-bootstrap ci-install-table-v1.
ci_install_choice() {
    case $1 in
        manager-00) choice=unavailable ;;
        manager-01) choice=platform ;;
        manager-10) choice=existing ;;
        manager-11) choice=existing ;;
        platform-Darwin/arm64) choice=macos-arm64; digest=87b2bd5a1b88a612ee8856df23499404b115870b5a8a8e008763c7cd51c8d412 ;;
        platform-Linux/x86_64) choice=linux-x64; digest=9c12c24f5eac6b6357e5265e2629166cc3005459037f5d747680a99e375ff2ab ;;
        *) choice=unsupported ;;
    esac
}

# Resolve and reject storage before any install or link changes.
decision_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
observed=$(python3 -B "$decision_dir/host_decisions.py" "$@")
newline='
'
policy=${observed%%"$newline"*}
MISE_DATA_DIR=${observed#*"$newline"}
MISE_DATA_DIR=${MISE_DATA_DIR%.}
export MISE_DATA_DIR
install_rust=${policy% *}
link_choices=${policy#* }

# Hosted jobs have a fresh filesystem. Fetch mise there when it is absent.
if command -v mise >/dev/null 2>&1; then manager_available=1; else manager_available=0; fi
if [ "${GITHUB_ACTIONS:-}" = true ]; then hosted=1; else hosted=0; fi
ci_install_choice "manager-$manager_available$hosted"
case $choice in
existing)
    mise=mise
    ;;
platform)
    ci_install_choice "platform-$(uname -s)/$(uname -m)"
    case $choice in unsupported) echo 'Unsupported runner platform' >&2; exit 1;; esac
    asset=$choice
    stage=$(mktemp -d "$RUNNER_TEMP/example-mise.XXXXXXXX")
    trap 'rm -rf -- "$stage"' EXIT
    mise=$stage/mise
    curl -fsSL "https://github.com/jdx/mise/releases/download/v2026.11.12/mise-v2026.11.12-$asset" -o "$mise"
    (cd "$stage" && echo "$digest  mise" | shasum -a 256 -c -)
    chmod +x "$mise"
    ;;
unavailable)
    echo "Install mise and run mise trust in the checkout" >&2
    exit 1
    ;;
esac
if [ "${GITHUB_ACTIONS:-}" = true ]; then
    export MISE_TRUSTED_CONFIG_PATHS="$PWD"
fi
# Use the Action outputs in hosted CI and the mise declarations for local checks.
tools='chrono-distribution chrono-diagnostics chrono-pr chrono-harness chrono-ci chrono-judge-ci chrono-worktree chrono-judge-registration chrono-judge-projects chrono-judge-filemap chrono-judge-routes chrono-inputs chrono-judge-cost chrono-judge-mixed chrono-judge-workflow verus'
if [ "$hosted" = 1 ]; then
    : "${CHRONO_CI_PR_EXECUTABLE:?missing fixed chrono-pr from the installation Action}"
    : "${CHRONO_CI_EXECUTABLE:?missing fixed chrono-ci from the installation Action}"
    : "${CHRONO_CI_DIAGNOSTICS_EXECUTABLE:?missing fixed chrono-diagnostics from the installation Action}"
    : "${CHRONO_CI_DISTRIBUTION_EXECUTABLE:?missing fixed chrono-distribution from the installation Action}"
    : "${CHRONO_CI_RUNNER_EXECUTABLE:?missing fixed chrono-harness from the installation Action}"
    : "${CHRONO_CI_WORKTREE_EXECUTABLE:?missing fixed chrono-worktree from the installation Action}"
    : "${CHRONO_CI_JUDGE_CI_EXECUTABLE:?missing fixed chrono-judge-ci from the installation Action}"
    : "${CHRONO_CI_JUDGE_FILEMAP_EXECUTABLE:?missing fixed chrono-judge-filemap from the installation Action}"
    : "${CHRONO_CI_JUDGE_PROJECTS_EXECUTABLE:?missing fixed chrono-judge-projects from the installation Action}"
    : "${CHRONO_CI_JUDGE_REGISTRATION_EXECUTABLE:?missing fixed chrono-judge-registration from the installation Action}"
    : "${CHRONO_CI_JUDGE_ROUTES_EXECUTABLE:?missing fixed chrono-judge-routes from the installation Action}"
fi
fixed_executable() {
    case $1 in
        cargo) printf '%s' "$archive_cargo" ;;
        rustc) printf '%s/rustc' "${archive_cargo%/*}" ;;
        chrono-pr) printf '%s' "${CHRONO_CI_PR_EXECUTABLE:-}" ;;
        chrono-ci) printf '%s' "${CHRONO_CI_EXECUTABLE:-}" ;;
        chrono-diagnostics) printf '%s' "${CHRONO_CI_DIAGNOSTICS_EXECUTABLE:-}" ;;
        chrono-distribution) printf '%s' "${CHRONO_CI_DISTRIBUTION_EXECUTABLE:-}" ;;
        chrono-harness) printf '%s' "${CHRONO_CI_RUNNER_EXECUTABLE:-}" ;;
        chrono-worktree) printf '%s' "${CHRONO_CI_WORKTREE_EXECUTABLE:-}" ;;
        chrono-judge-ci) printf '%s' "${CHRONO_CI_JUDGE_CI_EXECUTABLE:-}" ;;
        chrono-judge-filemap) printf '%s' "${CHRONO_CI_JUDGE_FILEMAP_EXECUTABLE:-}" ;;
        chrono-judge-projects) printf '%s' "${CHRONO_CI_JUDGE_PROJECTS_EXECUTABLE:-}" ;;
        chrono-judge-registration) printf '%s' "${CHRONO_CI_JUDGE_REGISTRATION_EXECUTABLE:-}" ;;
        chrono-judge-routes) printf '%s' "${CHRONO_CI_JUDGE_ROUTES_EXECUTABLE:-}" ;;
    esac
}

set --
for tool in $tools; do
    target=$(fixed_executable "$tool")
    if [ -z "$target" ]; then
        set -- "$@" "http:$tool"
    else
        case "$target" in
            "${RUNNER_TEMP:?missing runner temp}"/chrono-component.*/"$tool") test -x "$target" ;;
            *) printf 'Invalid verified %s path\n' "$tool" >&2; exit 1 ;;
        esac
    fi
done
mise_dir=$PWD
if [ "$hosted" = 1 ]; then
    if [ -z "${stage:-}" ]; then
        stage=$(mktemp -d "$RUNNER_TEMP/example-mise.XXXXXXXX")
        trap 'rm -rf -- "$stage"' EXIT
    fi
    mise_dir=$stage
    # Request a fresh GitHub asset redirect for each hosted installation.
    request=${stage##*/}
    sed "s|url = \"\(https://github\.com/chrono-harness/[^\"]*/releases/download/[^?\"#]*\)\"|url = \"\1?request=$request\"|" \
        .config/mise/conf.d/chrono-harness.toml > "$mise_dir/mise.toml"
    export MISE_TRUSTED_CONFIG_PATHS="$PWD:$mise_dir"
fi
# The harness unit and the standalone business check compile the Verus root.
if [ "$install_rust" = 1 ]; then
    "$mise" install rust
    archive_cargo=$("$mise" exec -- rustup which cargo)
    tools="$tools cargo rustc"
fi
mise_tools() {
    (cd "$mise_dir" && "$mise" "$@")
}
mise_tools install "$@"
mkdir -p .chrono-harness/bin
for tool in $tools; do
    target=$(fixed_executable "$tool")
    if [ -z "$target" ]; then
        target=$(mise_tools which "$tool")
    fi
    link=.chrono-harness/bin/$tool
    symlink=0
    same_target=0
    if [ -L "$link" ]; then
        symlink=1
        if [ "$(readlink "$link")" = "$target" ]; then same_target=1; fi
    fi
    if [ -e "$link" ]; then occupied=1; else occupied=0; fi
    link_key=$((4 * symlink + 2 * same_target + occupied + 1))
    case $(printf '%s' "$link_choices" | cut -c "$link_key") in
        k) continue ;;
        r) ln -sfn "$target" "$link" ;;
        c) ln -s "$target" "$link" ;;
        f) echo "Cannot install $tool: $link already exists and is not a symlink" >&2; exit 1 ;;
        *) echo "Invalid link decision for $tool" >&2; exit 1 ;;
    esac
done
