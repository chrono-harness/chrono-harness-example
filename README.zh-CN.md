# chrono-harness-example

[English](README.md) · [工具与检查](.chrono-harness/USAGE.zh-CN.md) · [产品规范](spec/catalog.zh-CN.json)

## 运行示例

在 macOS arm64 或 Linux x86_64 的仓库根目录使用 Python 3。程序读取 [message.txt](message.txt)，去掉两端登记的空白字符。第一条命令输出 `hello`。第二条命令通过时静默退出，返回 0。若报错，比较输入、预期值和实际值，再核对 [message.py](message.py) 与登记的边界用例。

```sh
python3 -B message.py
python3 -B check.py
```

## 用 Dependabot 更新 CI 组件

稳定版验收作业使用 `chrono-harness/chrono-harness-pr@完整提交` 安装组件。该 Action 的提交固定两个平台的下载地址和 SHA-256，实际下载对应平台的命令，校验后运行。Dependabot 使用本仓已启用的 `github-actions` 生态向 `dev` 提交新 SHA。回退该引用即可恢复旧版本；原有发行晋升路径仍单独验证预览。

检测、所选单元和汇总作业都通过[组合 Action](.chrono-harness/ci/fixed-components/action.yml) 从[固定配方](.config/mise/conf.d/chrono-harness.toml)安装 `chrono-ci`，并将已校验的路径交给启动器。Dependabot 为按提交固定的组件 Action 提交更新 PR。

这是一个独立的 Python 宿主。修改 message.py、check.py 或 message.txt 会触发 example 单元。修改 CI 配置会触发 harness 单元。GitHub Actions 用聚合检查报告结果，单元证据保留 1 天，聚合产物使用仓库的 GitHub Actions 保留期。

首次检出先运行 `mise trust`。每次运行 `mise run harness-setup` 都会为本机 mise 选择[各项 Chrono 命令](.chrono-harness/installer/request.json)的最新公开正式版。

运行 `sh .chrono-harness/ci/install.sh` 会按固定配方安装[批量安装清单](.chrono-harness/ci/batch-install.json)中的工具。在本机建立链接时，mise 可能根据有效的安装收据选用不同版本。查看 `.chrono-harness/bin/` 中的链接目标可确认检查将运行哪些程序。可用 `CHRONO_EXAMPLE_INSTALL_ROOT` 指定工作树外的安装目录。

首次离线运行也需要先检查工具存储目录，再报告缺少 mise。检出包含 Linux x86_64 和 macOS arm64 的已发布 Rust 安装器。原入口按平台启动它，固定组件顺序见 [batch-install.json](.chrono-harness/ci/batch-install.json)。两件程序来自同一份[发行及 SHA256SUMS](https://github.com/chrono-harness/chrono-harness-host-bootstrap/releases/tag/v0.1.20-alpha.1)。

项目登记标明生产脚本与专属测试的语言。scoped CI 调用本仓安装的 projects 判官核对配对并执行选中的计划。projects 通过已安装的 routes 校验计划和执行回执。

检查 Python 业务逻辑时运行 `python3 -B check.py`。验证 CI 配置和生成的工作流时运行 `.chrono-harness/bin/chrono-ci verify --host-root . --config .chrono-harness/ci/units.json`。安装目录的测试入口是 `python3 -B .chrono-harness/ci/check-install-location.py`。

`Installed PR client` 在修改安装配方的 PR 和 `dev` 落地后核对两平台的 `chrono-pr`。每个作业输出检出提交、实际安装的版本及摘要，并用该客户端读取已完成的 GitHub Actions 运行。重跑同一提交时可比较两次作业输出。回退单组件升级 PR 时，先核对撤销范围只包含该工具的版本、下载地址及摘要，再从回退 PR 的同一作业确认上一版。 [固定配方](.config/mise/conf.d/chrono-harness.toml) · [双平台工作流](.github/workflows/pr-adoption.yml)

GitHub Actions 自动合并依赖 PR 后，工作流从 CodeQL 完成事件取回实际合并 SHA，按该提交的安装 Action 在两平台验收。重跑时在 dev 派发 `pr-adoption.yml`，`codeql_attempt` 填原落地 CodeQL 的运行号和 attempt，例如 `46540974863/1`。

## 验证业务变更

在 GitHub Actions 查看 **Example / aggregate**。先看 `detect` 选出的单元，再看相同提交和尝试号下的单元报告与汇总。若单元失败，先读该操作的标准错误和退出码。缺少原件时保留未验证状态。

在开发工作树中运行 `sh .chrono-harness/ci/install.sh`，再执行 `export PATH="$PWD/.chrono-harness/bin:$PATH"` 和 `.chrono-harness/bin/chrono-harness check`。默认分支已登记七项判官，按变更选择业务和安装器的测试。

历史 `profile/full` 分支记录了同一 Python 业务早期的集成证明。支持 macOS 26 arm64 和 Ubuntu 24.04 x86_64。要查看已验收配置，从本仓检出运行以下命令。

```sh
git fetch origin profile/full
git show a2ef667c0424b61321b2b724ea3c2916b2155fca:.chrono-harness/config.json
```

在选用该配置的开发工作树中，使用 mise 和 `sh .chrono-harness/ci/install.sh` 将发行程序安装到工作树外。验收配方从已登记的基线和候选采集输入，在工作树中运行 `.chrono-harness/bin/chrono-harness check` 签发集成证明，并再次运行同一入口验证交付。每个平台的检查结果、证书摘要和实际执行程序数可查原始作业日志。[固定配置](https://github.com/chrono-harness/chrono-harness-example/tree/a2ef667c0424b61321b2b724ea3c2916b2155fca) · [可复现的完整命令](https://github.com/chrono-harness/chrono-harness-example/blob/3ee748be9379692b4ebbc6a40b4a9ff5ce2e387c/.github/full-native.py) · [双平台落地检查](https://github.com/chrono-harness/chrono-harness-example/actions/runs/45385225764)

## 本地任务工作树

工作树的 [闲置窗口](.chrono-harness/cleanup.json) 是 21600 秒。首次可靠观察、受管使用和最后写入都满六小时后才允许回收。使用方应通过工作树租约访问检出，未登记的外部读者无法由写入时间识别。任务中的 Python 缓存、工具链接和中间状态属于任务工作树，已安装的二进制位于共享安装目录。[检查原件](.chrono-harness/retention.json) 的诊断窗口仍为 24 小时。活跃、未交接或无法确认归属的原件继续受保护。

### 安装或刷新两小时定时维护

在主检出运行 `mise run harness-setup`，默认使用 `org.chrono-harness.example-timer` 安装或更新本克隆的定时服务。macOS 使用 launchd，Linux 使用 systemd 用户会话。CI、关联检出及设置 `CHRONO_WORKTREE_TIMER=off` 时跳过本次安装。已安装的服务继续运行。旧的 socket 服务仍可接收业务事件，原先另装的小时定时器应按下文逐实例停用。现有工作树有旧政策时先核实保管记录，按 `migrate --path` 迁移后再参与维护。

核对安装回执中 `operation` 为 `maintain`，`interval_seconds` 为 7200。实际处置查维护原件。需要恢复时按 `source_preservation` 的 `original_ref`、`index_ref` 和 `retained_ref` 分别读回原 HEAD、暂存区和工作区。先在新目录检出原 HEAD，依次用 `git read-tree --reset -u "$retained_ref"` 和 `git read-tree "$index_ref"`，再用 `git status` 核对暂存与未跟踪文件。恢复分支留在本地。未声明的忽略文件会阻止原树移除。

移动主检出前或停用定时时运行 `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix org.chrono-harness.example-timer`，等待当前轮次完成。另行安装的事件入口按下文独立停用。

### 为主检出启用事件触发的维护

在主检出运行 `sh .chrono-harness/ci/install.sh`，在交互 shell 执行 `export PATH="$PWD/.chrono-harness/bin:$PATH"`，并创建用户私有的 `.chrono-harness/state/`。工作树和 runner 在业务完成后向同一 Unix 数据报套接字发送事件。系统激活一个持有协调者排他租约的维护者，按登记的窗口处置工作树、原件和已启用的日志。宿主还登记了两个独立消费者，`chrono-pr pr-reminders` 清理已满 30 天的本地提醒，`chrono-distribution maintain` 回收已满 24 小时且读者已释放的安装下载。某项失败后，其余操作继续，维护报告保存各项真实结果。

到期只改变清理资格。定时唤醒、业务事件或显式运行 `.chrono-harness/bin/chrono-worktree maintain` 后会再次检查。各入口共用整机独占锁。事件服务未安装时业务 stderr 会报告 `wake-failed`，`requested` 表示数据报已发出，原始维护报告记录实际处置。

定时服务直接调用 `maintain`。事件通知和维护执行者忙时的请求转发需要 socket。若看到 `path must be shorter than SUN_LEN`，请在路径较短的主检出配置事件服务。两平台的[隔离验收](https://github.com/chrono-harness/chrono-harness-example/actions/runs/49828018054)核对了默认配置，实际执行使用短周期。

在 macOS 的用户会话中，从主检出运行以下命令。替换已安装的旧 job 时，先卸载同一检出的旧版本。安装路径需满足 Unix 套接字长度限制。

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

移动或删除主检出前，执行 `launchctl bootout "gui/$(id -u)/$label"` 并移除该 job 文件。

Linux 使用 systemd 用户 socket。以下命令从主检出运行，先停用该检出已安装的小时定时器，再安装 socket 和 service。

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

移动或删除主检出前，执行 `systemctl --user disable --now "$prefix@$instance.socket"`，等待该实例正在执行的维护结束。其他检出的实例继续独立运行。

在已登记的任务工作树中，开发者可运行 `chrono-worktree use --operation example.program` 或 `chrono-worktree use --operation example.check`。这两项 Python 操作均以 `-B` 运行并只读，在同一检出可以并行。宿主在 [.chrono-harness/cleanup.json](.chrono-harness/cleanup.json) 登记实际读取的源码与 message.txt。

## 维护规范

在实现 PR 中更新本产品能力的行为、验收条件和前置依赖。可在组织入口运行 `mise exec -- chrono-spec list example` 浏览本仓条款。[本产品规范](spec/catalog.zh-CN.json) · [SPEC 协议](https://github.com/chrono-harness/chrono-harness-main/blob/dev/spec/graph.md)

按[中文 PR 模板](.github/PULL_REQUEST_TEMPLATE.zh-CN.md)说明影响及检查。验收条件与规则摘要绑定到[英文规范](spec/catalog.json)和选中的英文规则。同步更新中文译本。
