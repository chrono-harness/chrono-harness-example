# chrono-harness-example

[简体中文](README.zh-CN.md) · [Tools and checks](.chrono-harness/USAGE.md) · [Product specification](spec/catalog.json)

## Run the example

Use Python 3 at the repository root on macOS arm64 or Linux x86_64. The program reads [message.txt](message.txt) and trims the registered whitespace characters from both ends. The first command prints `hello`. The second exits silently with status 0 on success. For a mismatch, compare the input, expected value and actual value in the error with [message.py](message.py) and the registered boundary cases.

```sh
python3 -B message.py
python3 -B check.py
```

<a id="用-dependabot-更新-ci-组件"></a>

## Update CI components with Dependabot

Changes to `message.py`, `check.py` or `message.txt` select the example unit. CI configuration selects the harness unit. GitHub Actions reports the combined result, keeps unit evidence for one day and applies the repository retention period to aggregate artifacts.

Run `mise trust` on first checkout. Each `mise run harness-setup` selects the latest public stable release of each [selected Chrono command](.chrono-harness/installer/request.json) for local use with mise.

For the registered check, `sh .chrono-harness/ci/install.sh` installs the [batch list](.chrono-harness/ci/batch-install.json) from the fixed recipe. When it links local commands into `.chrono-harness/bin/`, mise can select a different version from a valid setup receipt. Check the link targets to see which programs the check will run. Set `CHRONO_EXAMPLE_INSTALL_ROOT` to choose an external installation directory.

Even on a first offline run, the installer checks storage before reporting missing mise. The launcher selects the shipped Rust installer for Linux x86_64 or macOS arm64 and follows the batch order. Both binaries come from the same [release and SHA256SUMS](https://github.com/chrono-harness/chrono-harness-host-bootstrap/releases/tag/v0.1.20-alpha.1).

For detection, selected units and aggregation, the [composite action](.chrono-harness/ci/fixed-components/action.yml) installs `chrono-ci` from the [fixed recipe](.config/mise/conf.d/chrono-harness.toml) and passes its verified path to the launcher. Dependabot proposes updates to the component Actions pinned by commit. The projects judge checks the registered implementation and test languages and runs the selected plans. It uses the installed routes judge for plans and execution receipts.

The stable acceptance job uses `chrono-harness/chrono-harness-pr@FULL_COMMIT`. That action pins the URLs and SHA-256 digests for both platforms. It downloads and verifies the platform command before use. The `github-actions` ecosystem proposes new revisions against `dev`. Revert the reference to restore the previous version. Release promotion checks previews separately.

[Installed PR client](.github/workflows/pr-adoption.yml) checks both platforms on recipe PRs and after landing on `dev`. Compare the checkout commit, actual version and digest across runs. Each job reads a completed Actions run using the installed client. For a single-component rollback, verify only its version, URLs and digests change in the [fixed recipe](.config/mise/conf.d/chrono-harness.toml). Confirm the old version in the same job on the revert PR.

For dependency PRs merged automatically by Actions, the CodeQL completion event supplies the actual merge SHA. Both platforms use the install action pinned at that commit. For a replay, dispatch `pr-adoption.yml` on dev with the original CodeQL run and attempt in `codeql_attempt`, for example `46540974863/1`.

<a id="验证业务变更"></a>

## Verify a change

In a registered development worktree run `sh .chrono-harness/ci/install.sh`, then `export PATH="$PWD/.chrono-harness/bin:$PATH"` and `.chrono-harness/bin/chrono-harness check`. Seven judges select business and installer tests by impact. Run `python3 -B check.py` for the program, `.chrono-harness/bin/chrono-ci verify --host-root . --config .chrono-harness/ci/units.json` for CI and workflow agreement, and `python3 -B .chrono-harness/ci/check-install-location.py` for installation paths.

In **Example / aggregate**, inspect the units chosen by `detect`, then the unit reports and aggregate for that commit and attempt. On failure read the operation’s stderr and exit code first. Missing originals leave the outcome unverified.

The historical `profile/full` branch records an earlier integration proof for the same Python program on macOS 26 arm64 and Ubuntu 24.04 x86_64. Inspect it from this checkout.

```sh
git fetch origin profile/full
git show a2ef667c0424b61321b2b724ea3c2916b2155fca:.chrono-harness/config.json
```

With that profile, mise and the installer placed releases outside the worktree. The recipe collected inputs from registered commits and ran the same check twice to issue an integration certificate and verify delivery. The logs record results, certificate digests and the number of programs actually executed per platform. [Fixed configuration](https://github.com/chrono-harness/chrono-harness-example/tree/a2ef667c0424b61321b2b724ea3c2916b2155fca) · [Original commands](https://github.com/chrono-harness/chrono-harness-example/blob/3ee748be9379692b4ebbc6a40b4a9ff5ce2e387c/.github/full-native.py) · [Landing checks](https://github.com/chrono-harness/chrono-harness-example/actions/runs/45385225764)

<a id="本地任务工作树"></a>

## Manage local worktrees

The [idle window](.chrono-harness/cleanup.json) is 21600 seconds. Six hours must have passed since the first reliable observation, managed use and last write. Use a worktree lease for access. Write timestamps cannot identify unregistered readers. Python caches, tool links and intermediate state belong to the task worktree. Installed binaries stay in shared storage. [Original reports](.chrono-harness/retention.json) have a 24-hour diagnostic window. Active reports, pending handoffs and unknown ownership remain protected.

<a id="安装或刷新两小时定时维护"></a>

### Install or refresh the two-hour timer

Run `mise run harness-setup` in the primary checkout. It installs or updates the timer with the prefix `org.chrono-harness.example-timer` using launchd on macOS or a systemd user session on Linux. CI, linked worktrees and `CHRONO_WORKTREE_TIMER=off` skip installation. Existing timers keep running. The old socket can still receive business events. Disable separately installed hourly timers per instance as shown below. For old worktree policies, check custody records and use `migrate --path` before maintenance.

Check the installation receipt for `operation` equal to `maintain` and `interval_seconds` equal to 7200. Use the maintenance report to see what actually happened. To recover, take `original_ref`, `index_ref` and `retained_ref` from `source_preservation`. They identify the original HEAD, index and working tree. Check out the original HEAD in a fresh directory. Set the shell variables from the receipt. Run `git read-tree --reset -u "$retained_ref"`, then `git read-tree "$index_ref"` and inspect staged and untracked files with `git status`. Recovery branches stay local. Undeclared ignored files prevent removal of the old tree.

Before moving the primary checkout or stopping the timer, run `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix org.chrono-harness.example-timer` and wait for the current round. Disable any separate event service independently.

<a id="为主检出启用事件触发的维护"></a>

### Enable event-driven maintenance

In the primary checkout run `sh .chrono-harness/ci/install.sh`, export `PATH="$PWD/.chrono-harness/bin:$PATH"` in your shell and create a private `.chrono-harness/state/` directory. Worktree and runner send completion events to a Unix datagram socket. The system activates a maintainer with an exclusive coordinator lease. It handles worktrees, reports and enabled logs within registered windows. Independent consumers run `chrono-pr pr-reminders` for 30-day-old reminders and `chrono-distribution maintain` for downloads older than 24 hours with no active readers. Each operation reports its own outcome. A failure allows the others to continue.

Expiry makes an object eligible for another check during a scheduled wake, business event or explicit `.chrono-harness/bin/chrono-worktree maintain`. All entries share the machine lock. A missing service produces `wake-failed` on stderr. A `requested` result means the datagram was sent. Read the maintenance report for actual disposal.

The timer calls `maintain` directly. Notifications and forwarding while the maintainer is busy need the socket. For `path must be shorter than SUN_LEN`, use a primary checkout with a shorter path. [Isolated checks on both platforms](https://github.com/chrono-harness/chrono-harness-example/actions/runs/49828018054) verified the defaults and used shorter test intervals.

On macOS run the following in your user session. Unload any previous job for this checkout before replacing it. Check the socket path length.

```sh
root=$(pwd -P)
label=org.chrono-harness.example-maintenance.$(printf %s "$root" | shasum -a 256 | cut -c1-16)
job="$HOME/Library/LaunchAgents/$label.plist"
install -d -m 0700 "$root/.chrono-harness/state"
mkdir -p "$HOME/Library/LaunchAgents"
if launchctl print "gui/$(id -u)/$label" >/dev/null 2>&1; then
  launchctl bootout "gui/$(id -u)/$label"
fi
cp .chrono-harness/maintenance.launchd.plist "$job" &&
plutil -replace Label -string "$label" "$job" &&
plutil -replace WorkingDirectory -string "$root" "$job" &&
plutil -replace EnvironmentVariables.PATH -string "$root/.chrono-harness/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin" "$job" &&
plutil -remove ProgramArguments.0 "$job" &&
plutil -insert ProgramArguments.0 -string "$root/.chrono-harness/bin/chrono-worktree" "$job" &&
plutil -replace Sockets.Maintenance.SockPathName -string "$root/.chrono-harness/state/maintenance.sock" "$job" &&
launchctl bootstrap "gui/$(id -u)" "$job"
```

Before moving or deleting this checkout, run `launchctl bootout "gui/$(id -u)/$label"` and remove its job file.

On Linux disable the older hourly timer for this instance, then install the systemd user socket and service.

```sh
root=$(pwd -P)
units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
install -d -m 0700 "$root/.chrono-harness/state"
install -d "$units"
instance=$(systemd-escape --path "$root")
prefix=chrono-harness-example-maintenance
if [ -f "$units/$prefix@.timer" ]; then
  systemctl --user disable --now "$prefix@$instance.timer"
fi
install -m 0644 ".chrono-harness/$prefix@.service" ".chrono-harness/$prefix@.socket" "$units/"
systemctl --user daemon-reload
systemctl --user enable --now "$prefix@$instance.socket"
```

Before moving or deleting the primary checkout, run `systemctl --user disable --now "$prefix@$instance.socket"` and wait for active maintenance to finish. Other checkout instances run independently.

In a registered task worktree use `chrono-worktree use --operation example.program` or `chrono-worktree use --operation example.check`. Both read-only Python operations use `-B` and can run concurrently in one checkout. [cleanup.json](.chrono-harness/cleanup.json) registers their sources and `message.txt`.

## Maintain the specification

Update behavior, acceptance criteria and prerequisites in implementation PRs. At the project entry point use `mise exec -- chrono-spec list example`. [Catalog](spec/catalog.json) · [SPEC protocol](https://github.com/chrono-harness/chrono-harness-main/blob/dev/spec/graph.md)

Use the [PR template](.github/PULL_REQUEST_TEMPLATE.md) to describe impact and checks. Bind criteria and rule digests to the English catalog and selected English rules. Keep the Chinese translation in sync.
