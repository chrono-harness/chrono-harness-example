<a id="chrono-harnesschrono-harness-example-工具入口"></a>

# Tools for chrono-harness-example

[简体中文](USAGE.zh-CN.md) · [Example and recovery](../README.md) · [Project index](https://github.com/chrono-harness/chrono-harness-main) · [Attribution](../docs/licenses/methodology-attribution.md)

This repository is a Python example. The example unit tests the program and the harness unit checks registration. Submit changes to `dev`. Stable releases use `main`.

Selected components include `cache`, `ci`, `diagnostics`, `distribution`, `harness`, `host-bootstrap`, `host-release`, `inputs`, `instructions`, `judge-ci`, `judge-cost`, `judge-filemap`, `judge-mixed`, `judge-projects`, `registration`, `judge-routes`, `judge-workflow`, `pr`, `test-git`, `worktree` and `verus`.

## Install and select versions

Run `mise trust` on first checkout. Each `mise run harness-setup` resolves the latest public stable release of each selected Chrono command. The [Copier answers](template-answers.yml) set `tool_install_channels` to `stable` and leave `tool_versions` empty. To pin a command, set its release tag in `tool_versions` and regenerate the [installer request](installer/request.json). The `pinned` channel reads the [fixed recipe](../.config/mise/conf.d/chrono-harness.toml).

Use `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` for one installation of the latest previews. You can substitute `stable` or an exact `v` tag available for all selected commands. Run ordinary setup again to restore the saved choices. The same policy applies on branches, tags and detached commits. CI uses its registered batch installer for the check tools.

The installer writes versions, platform digests and two input digests to `.chrono-harness/state/tool-selection/versions.toml`. The keys `_chrono_pins_sha256` and `_chrono_request_sha256` identify the fixed recipe and installer request. After a checkout change, mise ignores a selection whose inputs no longer match. Rerun setup and inspect `mise current`. A failed digest check preserves the last successful receipt.

## Rules and contributions

Refresh the root guide with `mise run harness-setup`. Set [rules.json](rules.json) to `all` with optional `exclude`, `only` with `include` for individual rule IDs or `off` to disable inheritance. Follow the [contribution guide](https://github.com/chrono-harness/chrono-harness-instructions/blob/dev/docs/contributing.md). Review reminders returned by PR operations. Query GitHub with `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA`.

<a id="本仓验证"></a>

## Verify the host

In a registered development worktree run `sh .chrono-harness/ci/install.sh`, then `export PATH="$PWD/.chrono-harness/bin:$PATH"` and `.chrono-harness/bin/chrono-harness check`. Seven judges select [business checks](../check.py) and [installer tests](ci/check-install-location.py) from the change. The Ubuntu example and harness jobs use the same entry point. The aggregate reads original unit reports.

Run `sh .chrono-harness/ci/native.sh all` from the repository root to install all five native files for this platform. Use rustup with Rust 1.100.1 and Python 3.9 or newer. Linux x86_64 requires the `x86_64-unknown-linux-musl` target and uses `rust-lld` for the PR program. macOS requires arm64. The build checks the [source hashes](ci/native-inputs.sha256), uses the locked dependencies and prints each installed SHA-256. Keep the output in the ignored `.chrono-harness/state/native/` directory.

The harness builds the policy, installer checks and archive extension before testing them. Workflows can select `policy`, `archive` or `pr` individually. A fresh checkout can still run the offline installer, example and installer checks with the bundled files. Before using the archive or PR entry directly, run `sh .chrono-harness/ci/native.sh archive` or `sh .chrono-harness/ci/native.sh pr`. These entries stop before writing anything if their program is missing. After a source change, update the affected source hashes and verify fresh builds on both platforms before updating any launcher pins.

Run `bash .chrono-harness/ci/pr-adoption.sh [PIN BINARY]` to verify the installed chrono-pr. Omit both arguments for mise selection or provide the recipe and executable together. The launcher checks the PR program against the platform hashes before execution. The launcher rejects an unrecognized build.

## Troubleshoot failures

For `Unsupported runner platform`, use Linux x86_64 or macOS arm64. If the installation directory is inside the worktree, point `CHRONO_EXAMPLE_INSTALL_ROOT` outside it. For `Invalid PR adoption executable checksum`, stop using the program and check the launcher and binary from the same commit before retrying. For a template mismatch, compare the reported file with the output of the saved release. If local guidance is missing, verify that both usage guides retain the Python example steps. See [worktree recovery](../README.md#manage-local-worktrees) for maintenance errors.

## Switch languages

This example defaults to English. Choose English or Simplified Chinese in a clean checkout. Run `mise run harness-setup` again and commit the generated files, answers and FILEMAP updates together.

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml --skip-answered --ask language
```

## When Verus starts but Z3 does not

The template supports the Z3 solver bundled with the pinned Verus package. `verus --version` can succeed even when the system cannot load Z3. On Linux x86_64, the Z3 shipped with Verus `0.2026.12.06.d8ac11a` needs glibc and libstdc++ providing `GLIBC_2.38` and `GLIBCXX_3.4.32`, respectively. Check the runtime on both your machine and the CI runner.

Read the original `stderr` from your project's failed Verus operation. If the loader reports missing libraries for Z3, use a compatible OS image with those libraries. The template has no custom solver path option. Keep environment isolation and the pinned package intact.

Rerun the same check on the same source and confirm that the proof actually ran, succeeded and verified the expected items. A skipped operation or zero verified items cannot confirm recovery.

<a id="工作树自动维护"></a>

## Automatic worktree maintenance

In the primary checkout, `mise run harness-setup` installs the [pinned worker](maintenance-worker.toml) to check the [host policy](cleanup.json) every two hours. After six idle hours it checks for active users and preserves source changes before removing eligible worktrees. The original branch stays unchanged. Protected directories remain in place. See [worktree recovery](../README.md#manage-local-worktrees) to locate the original commit, index and working tree refs in the receipt.

CI and linked checkouts skip installation. Use `CHRONO_WORKTREE_TIMER=off mise run harness-setup` to skip this installation only. To stop an existing service, run `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix org.chrono-harness.example-timer` in the primary checkout.
