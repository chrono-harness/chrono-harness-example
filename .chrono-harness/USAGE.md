# chrono-harness/chrono-harness-example 工具入口

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

本仓是 Python 业务示例。业务代码和登记检查分别由 example 与 harness 单元验证。

开发分支为 `dev`，正式分支为 `main`。本仓选装 `cache`、`ci`、`diagnostics`、`distribution`、`harness`、`host-bootstrap`、`host-release`、`inputs`、`instructions`、`judge-ci`、`judge-cost`、`judge-filemap`、`judge-mixed`、`judge-projects`、`registration`、`judge-routes`、`judge-workflow`、`pr`、`test-git`、`worktree`、`verus`。

[组织协作规范](https://github.com/chrono-harness/chrono-harness-instructions/blob/dev/docs/contributing.md)

首次检出运行 `mise trust` 和 `mise run harness-setup`。本仓默认安装策略为 `pinned`。固定配方读取 [.config/mise/conf.d/chrono-harness.toml](../.config/mise/conf.d/chrono-harness.toml)。模板答案 `tool_versions` 可以按工具命令指定精确标签。临时运行 `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` 会为已选组织工具安装各自最新测试版，也可以把 `preview` 换成 `stable` 或精确的 `v` 标签。再次运行普通安装即可恢复本仓选择。本仓 CI 的业务启动器按登记安装检查所需的工具。各分支、标签和 detached HEAD 使用相同规则。

刷新根指南使用 `mise run harness-setup`。`.chrono-harness/rules.json` 可用 `all` 配合 `exclude`，或 `only` 配合 `include` 逐项选择规则 ID，`off` 关闭继承。

用 `mise exec -- chrono-pr pr-reminders` 查看本地提醒，再运行 `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA` 查询 GitHub。

## 本仓验证

在已登记的开发工作树中运行 `sh .chrono-harness/ci/install.sh` 安装工具，再运行 `.chrono-harness/bin/chrono-harness check`。七项判官按变更选择 [业务检查](../check.py) 和 [安装器测试](ci/check-install-location.py)。CI 在 Ubuntu 的 example 和 harness 两个单元运行同一入口，汇总作业读取两个单元的原始报告。

原 `bash .chrono-harness/ci/pr-adoption.sh [PIN BINARY]` 运行已安装 chrono-pr 的采用检查。零参数时由 mise 选择组件，显式传入时使用指定配方与程序。启动器选择并校验相邻的 Rust 程序。源码和两平台产物位于 `.chrono-harness/ci/pr-adoption/`。用 Rust 1.100.1 及该目录的 Cargo.lock 执行 `cargo build --release --locked --bin example-pr-adoption` 生成本机程序。Linux x86_64 产物使用 `--target x86_64-unknown-linux-musl` 和链接器 `rust-lld`。

本仓的 chrono-diagnostics 跟随最新正式版；其他命令使用本仓固定配方。每次运行 `mise run harness-setup` 都重新解析 diagnostics 的正式通道。

要切换项目语言，在干净的工作区运行以下命令选择英文或简体中文。将生成文件和答案一起提交。

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml --skip-answered --ask language
```

## 工作树自动维护

在主检出运行 `mise run harness-setup` 会安装[固定版本](maintenance-worker.toml)的维护程序，每两小时检查一次[本仓登记](cleanup.json)。关联工作树连续闲置六小时后，维护程序核对使用者并先保全源码。原分支保持不变。未解除保护的目录继续保留。需要恢复时按[工作树恢复说明](https://github.com/chrono-harness/chrono-harness-worktree/blob/v0.1.36/README.md#到期工作树在哪一轮进入清理)读取回执中的原提交、暂存和工作区引用。

CI 和关联检出跳过安装。`CHRONO_WORKTREE_TIMER=off mise run harness-setup` 只跳过本次安装。停用已有服务请从主检出执行 `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix org.chrono-harness.example-timer`。
