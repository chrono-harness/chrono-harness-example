# chrono-harness/chrono-harness-example 工具入口

[English](USAGE.md) · [示例与恢复](../README.zh-CN.md) · [中文规则原文](https://github.com/chrono-harness/chrono-harness-instructions/blob/8ca5c8c09a47aeececce1a963678d4263520e0eb/rules.json) · [来源说明](../docs/licenses/methodology-attribution.zh-CN.md)

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

本仓是 Python 业务示例。业务代码和登记检查分别由 example 与 harness 单元验证。

开发分支为 `dev`，正式分支为 `main`。本仓选装 `cache`、`ci`、`diagnostics`、`distribution`、`harness`、`host-bootstrap`、`host-release`、`inputs`、`instructions`、`judge-ci`、`judge-cost`、`judge-filemap`、`judge-mixed`、`judge-projects`、`registration`、`judge-routes`、`judge-workflow`、`pr`、`test-git`、`worktree`、`verus`。

[组织协作规范](https://github.com/chrono-harness/chrono-harness-instructions/blob/dev/docs/contributing.md)

## 安装与选版

首次检出先运行 `mise trust`。每次运行 `mise run harness-setup` 都会为每个已选 Chrono 命令解析最新公开正式版。[模板答案](template-answers.yml) 中的 `tool_install_channels` 为 `stable`，`tool_versions` 为空。要单独固定命令，在 `tool_versions` 指定发行标签并重新生成[安装请求](installer/request.json)。`pinned` 通道读取[固定配方](../.config/mise/conf.d/chrono-harness.toml)。

临时运行 `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` 会安装各自最新测试版，也可以把 `preview` 换成 `stable` 或所有已选命令都提供的精确 `v` 标签。再次运行普通安装即可恢复本仓选择。各分支、标签和 detached HEAD 使用相同规则。CI 按登记的批量安装清单安装检查工具。

安装器把工具版本、平台摘要和两个输入摘要写入 `.chrono-harness/state/tool-selection/versions.toml`。`_chrono_pins_sha256` 对应固定配方，`_chrono_request_sha256` 对应安装请求。更换提交后若两者与当前文件不符，mise 忽略旧选择。重新运行安装并核对 `mise current`。摘要校验失败时保留上次成功的收据。

## 规则与协作

刷新根指南使用 `mise run harness-setup`。`.chrono-harness/rules.json` 可用 `all` 配合 `exclude`，或 `only` 配合 `include` 逐项选择规则 ID，`off` 关闭继承。

使用 PR 命令时留意附带的提醒。运行 `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA` 查询 GitHub。

## 本仓验证

在已登记的开发工作树中运行 `sh .chrono-harness/ci/install.sh` 安装工具，再运行 `export PATH="$PWD/.chrono-harness/bin:$PATH"` 和 `.chrono-harness/bin/chrono-harness check`。七项判官按变更选择 [业务检查](../check.py) 和 [安装器测试](ci/check-install-location.py)。CI 在 Ubuntu 的 example 和 harness 两个单元运行同一入口，汇总作业读取两个单元的原始报告。

在仓库根目录运行 `sh .chrono-harness/ci/native.sh all`，安装当前平台的五个原生文件。准备 rustup、Rust 1.100.1 和 Python 3.9 或更高版本。Linux x86_64 需要安装 `x86_64-unknown-linux-musl` 目标，PR 程序使用 `rust-lld` 链接。macOS 使用 arm64。构建会核对[源码摘要](ci/native-inputs.sha256)，按锁文件编译并输出各产物的 SHA-256。产物留在 Git 忽略的 `.chrono-harness/state/native/` 目录。

宿主检查先构建策略、安装检查和归档扩展，再运行相应验收。工作流可单独选择 `policy`、`archive` 或 `pr`。干净检出仍可用随仓文件离线启动安装器、示例和安装检查。直接使用归档或 PR 入口前，分别运行 `sh .chrono-harness/ci/native.sh archive` 或 `sh .chrono-harness/ci/native.sh pr`。缺少对应程序时，入口会在写入前退出。源码变更后更新相应的输入摘要，先在两平台验证新产物，再更新启动器的固定摘要。

用 `bash .chrono-harness/ci/pr-adoption.sh [PIN BINARY]` 验证已安装的 chrono-pr。零参数时由 mise 选择组件，显式传入时使用指定配方与程序。启动器在运行前核对平台对应的 PR 程序摘要。启动器会拒绝未知构建。

## 定位故障

`Unsupported runner platform` 表示平台不在 Linux x86_64 和 macOS arm64 支持范围内。若安装目录位于工作树内，把 `CHRONO_EXAMPLE_INSTALL_ROOT` 指向外部目录。遇到 `Invalid PR adoption executable checksum` 时停止使用该程序，核对同一提交的启动器和程序后再运行。模板比对失败时，按报告路径核对已保存的版本和生成结果。若缺少本仓说明，检查两份使用指南是否都保留了 Python 示例的本地步骤。工作树与维护服务报错见[恢复说明](../README.zh-CN.md#本地任务工作树)。

## 切换语言

要切换项目语言，在干净的工作区运行以下命令选择英文或简体中文。重新运行 `mise run harness-setup`。将生成文件、答案和 FILEMAP 登记一起提交。本示例采用英文作为默认入口，中文见本页。

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml --skip-answered --ask language
```

## Verus 能启动，Z3 却无法运行

模板支持固定 Verus 发行包随附的 Z3 求解器。即使系统无法加载 Z3，`verus --version` 也可能成功。Linux x86_64 上，Verus `0.2026.12.06.d8ac11a` 随附的 Z3 需要 glibc 提供 `GLIBC_2.38`，libstdc++ 提供 `GLIBCXX_3.4.32`。本机和 CI 运行环境都要满足这些要求。

查看本项目失败的 Verus 操作的原始 `stderr`。如果加载器报告 Z3 缺少运行库，请换用提供这些库的兼容系统镜像。模板不支持自定义求解器路径。保留环境隔离和固定的发行包。

用相同源码重跑同一检查，确认该项证明实际执行、通过且验证了预期项目。跳过操作或验证数为零都不能证明已经恢复。

## 工作树自动维护

在主检出运行 `mise run harness-setup` 会安装[固定版本](maintenance-worker.toml)的维护程序，每两小时检查一次[本仓登记](cleanup.json)。关联工作树连续闲置六小时后，维护程序核对使用者并先保全源码。原分支保持不变。未解除保护的目录继续保留。需要恢复时按[工作树恢复说明](https://github.com/chrono-harness/chrono-harness-worktree/blob/v0.1.36/README.md#到期工作树在哪一轮进入清理)读取回执中的原提交、暂存和工作区引用。

CI 和关联检出跳过安装。`CHRONO_WORKTREE_TIMER=off mise run harness-setup` 只跳过本次安装。停用已有服务请从主检出执行 `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix org.chrono-harness.example-timer`。
