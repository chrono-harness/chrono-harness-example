# Python 示例工作指南

[English](CLAUDE.md) · [示例首页](README.zh-CN.md) · [工具入口](.chrono-harness/USAGE.zh-CN.md)

从 [Chrono Harness 项目入口](https://github.com/chrono-harness/chrono-harness-main)查找组件、开发仓库和示例。分支和安装步骤见工具入口。`example` 单元验证 Python 业务，`harness` 单元验证登记。

## 本仓开发

修改 [message.py](message.py) 后运行 `python3 -B check.py`。修改 CI 登记后依次运行以下命令，核对生成的工作流与登记是否一致。

```sh
sh .chrono-harness/ci/install.sh
.chrono-harness/bin/chrono-ci verify --host-root . --config .chrono-harness/ci/units.json
```

运行 `python3 -B .chrono-harness/ci/check-install-location.py` 检查安装目录。

升级模板或切换选项时，在同一提交更新 [FILEMAP](.chrono-harness/FILEMAP.json)。逐项登记新增、删除或改名的受跟踪输入，包括规则选择和许可。CI 分别核对变更前后两个提交的实际文件及其登记。

## 基础指令

本仓在 [rules.json](.chrono-harness/rules.json) 中选择了全部[上游中文规则](https://github.com/chrono-harness/chrono-harness-instructions/blob/8dcd13aca90e4ec070799c7b94e22cfcf90b0835/rules.json)。按规则 ID 可对照 [CLAUDE.md](CLAUDE.md) 中的英文生成块。规则来源和许可见[来源说明](docs/licenses/methodology-attribution.zh-CN.md)和 [Apache-2.0](docs/licenses/trureturing-Apache-2.0.txt)。

## 本仓追加指令

本仓特有的说明写在 [CLAUDE.md](CLAUDE.md) 的生成块之外，并同步更新本页。根目录的 `AGENTS.md` 是指向 `CLAUDE.md` 的相对符号链接。
