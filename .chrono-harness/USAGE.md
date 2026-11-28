# chrono-harness-example 使用说明

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

本仓是 Python 业务示例。业务代码和登记检查分别由 example 与 harness 单元验证。

开发分支为 `dev`。日常 PR 合入开发分支，正式版从 `main` 发布。

首次检出运行 `mise trust` 和 `mise run harness-setup`。工具版本见 [.config/mise/conf.d/chrono-harness.toml](../.config/mise/conf.d/chrono-harness.toml)。

开始任务时运行 `mise run harness-setup` 刷新根指南，成功后重新阅读本仓的 `AGENTS.md` 或 `CLAUDE.md`。完整规则和本仓开发步骤见根 [CLAUDE.md](../CLAUDE.md)。

用 `mise exec -- chrono-pr pr-reminders` 查看本地提醒，再运行 `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA` 查询 GitHub。

## 本仓验证

业务实现位于 [`message.py`](../message.py)，验收用例位于 [`check.py`](../check.py)。修改业务后运行 `python3 -B check.py`。修改 CI 登记后运行 `sh .chrono-harness/ci/install.sh` 和 `.chrono-harness/bin/chrono-ci verify --host-root . --config .chrono-harness/ci/units.json`。安装目录的测试入口是 `python3 -B .chrono-harness/ci/check-install-location.py`。

完整配置的宿主证明使用 `verify.installer-storage`，由 harness 单元随受影响的安装和启动测试执行。安装器使用现有的 Verus 发行配置和 Rust 1.95.0。启动脚本的观察来自 GitHub 工件及运行回执、Git、Python JSON／ZIP 解码和 SHA-256，以及文件路径和长度。Verus 源码登记工件准入、启动匹配和安装选择，Python 和 shell 保留命令执行、原件读取与复制。full 的非符号链接目标由 `ln -s` 处理，dev 对已占用的非符号链接目标返回诊断。
