"""Render the example's selected release and exercise its adopted files."""
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

import yaml
from copier import run_copy


sys.path.insert(0, str(Path(__file__).resolve().parents[1] / ".chrono-harness/ci"))
from host_decisions import require


def require_adoption(rule, observed, error, expected=None):
    require("adoption", rule, observed, error, expected)


RELEASE_VERIFIER = re.compile(
    rb"(?m)^(        uses: chrono-harness/chrono-harness-host-release@)([a-f0-9]{40})$"
)


def normalize_release_verifier(workflow):
    pins = {match[1] for match in RELEASE_VERIFIER.findall(workflow)}
    if len(pins) != 1:
        raise ValueError("expected one fixed chrono-host-release reference throughout the roadmap")
    return RELEASE_VERIFIER.sub(rb"\g<1>PIN", workflow)


def verify(rendered):
    host = Path.cwd()
    answers = yaml.safe_load((host / ".chrono-harness/template-answers.yml").read_text())
    source = answers["_src_path"]
    tag = answers["_commit"]
    error = "expected a tagged chrono-harness template release"
    require_adoption("source", source, error)
    require_adoption("tag", tag, error)
    remote = "https://github.com/" + source.removeprefix("gh:") + ".git"
    ref = "refs/tags/" + tag
    commit, found = subprocess.check_output(["git", "ls-remote", "--exit-code", remote, ref], text=True).split()
    error = "cannot resolve the selected template tag"
    require_adoption("ref", found, error, ref)
    require_adoption("commit", commit, error)
    data = {key: value for key, value in answers.items() if not key.startswith("_")}
    manifest = ".config/mise/conf.d/chrono-harness.toml"
    host_config = tomllib.loads((host / manifest).read_text())
    release_tool = host_config["tools"]["http:chrono-host-release"]
    data["host_release_artifact"] = {
        "version": release_tool["version"],
        "linux_sha256": release_tool["platforms"]["linux-x64"]["checksum"].removeprefix("sha256:"),
        "macos_sha256": release_tool["platforms"]["macos-arm64"]["checksum"].removeprefix("sha256:"),
    }
    run_copy(source, rendered, vcs_ref=commit, data=data, defaults=True, quiet=True)
    print(f"Rendered {source}@{tag} from {commit} for {answers['repository']}")
    error = "the example has lost its adopted agent guide"
    rendered_guide = os.readlink(rendered / "AGENTS.md")
    host_guide = os.readlink(host / "AGENTS.md")
    require_adoption("guide-pair", rendered_guide, error, host_guide)
    require_adoption("guide", host_guide, error)
    for path in [".chrono-harness/install-tools.sh", ".chrono-harness/installer/mise.toml",
                 ".chrono-harness/installer/request.json", ".config/mise/conf.d/.gitignore",
                 ".config/mise/conf.d/selected-chrono-harness.toml",
                 ".github/dependabot.yml", ".github/workflows/dependabot-auto-merge.yml",
                 ".github/roadmap.cjs",
                 ".github/PULL_REQUEST_TEMPLATE.md", ".github/ISSUE_TEMPLATE/bug.yml",
                 ".github/ISSUE_TEMPLATE/documentation.yml", ".github/ISSUE_TEMPLATE/enhancement.yml",
                 ".github/ISSUE_TEMPLATE/question.yml", "docs/licenses/methodology-attribution.md", "docs/licenses/trureturing-Apache-2.0.txt"]:
        require_adoption("file", (rendered / path).read_bytes(),
                         "installed template file differs: " + path, (host / path).read_bytes())
    roadmap = ".github/workflows/issue-roadmap.yml"
    require_adoption("file", normalize_release_verifier((rendered / roadmap).read_bytes()),
                     "installed template file differs: " + roadmap,
                     normalize_release_verifier((host / roadmap).read_bytes()))
    rendered_config = tomllib.loads((rendered / manifest).read_text())
    require_adoption("local-retention", answers.get("local_check_retention"),
                     "the example uses its registered worktree maintenance")
    require_adoption("native-retention", answers.get("native_check_keep_seconds"),
                     "the Python example does not produce native compilation directories")
    for root in (host, rendered):
        require_adoption("standalone-retention", (root / ".chrono-harness/maintain-checks.json").exists(),
                         "unexpected standalone retention request in the example")
        tasks = tomllib.loads((root / manifest).read_text())["tasks"]
        require_adoption("second-maintenance", "harness-maintain-checks" in tasks,
                         "unexpected second maintenance task in the example")
    require_adoption("setup", host_config["tasks"]["harness-setup"]["run"],
                     "host setup must use the rendered tool installer", rendered_config["tasks"]["harness-setup"]["run"])
    require_adoption("auto-install", host_config["settings"]["task"]["run_auto_install"],
                     "setup must resolve tools before mise installs them")
    selected = rendered_config["tools"]
    installed = host_config["tools"]
    require_adoption("tools", set(installed), "installed tools differ from the host's Copier selection",
                     set(selected))
    for name in selected:
        require_adoption("executable", installed[name].get("bin", name),
                         "different installed executable for " + name, selected[name].get("bin", name))
    usage = (host / ".chrono-harness/USAGE.md").read_text()
    require_adoption("usage", "本仓是 Python 业务示例" in usage,
                     "the example has lost its local usage instructions")


def install_diagnostics(rendered):
    config_dir = rendered / ".config/mise/conf.d"
    shutil.copyfile(".config/mise/conf.d/chrono-harness.toml", config_dir / "chrono-harness.toml")
    tools = tomllib.loads((config_dir / "chrono-harness.toml").read_text())["tools"]
    tool = "http:chrono-diagnostics"
    version = tools[tool]["version"]
    disabled = ",".join(name for name in tools if name != tool)
    env = {**os.environ, "MISE_DISABLE_TOOLS": disabled, "MISE_TRUSTED_CONFIG_PATHS": str(rendered)}
    env.pop("CHRONO_TOOL_CHANNEL", None)
    command = ["sh", ".chrono-harness/install-tools.sh"]
    receipt = rendered / ".chrono-harness/state/tool-selection/versions.toml"
    recipe = config_dir / "chrono-harness.toml"
    fixed_env = {**env, "CHRONO_CI_FIXED_PINS": str(recipe)}
    subprocess.run(command, cwd=rendered, env=fixed_env, check=True)
    fixed_receipt = receipt.read_bytes()
    selected = tomllib.loads(fixed_receipt.decode())
    require_adoption("exact-names", sorted(selected), "the fixed recipe installed unexpected tools")
    require_adoption("exact-version", selected["chrono-diagnostics"][0],
                     "the installer did not use the fixed diagnostics recipe", version)

    bad_recipe = rendered / "invalid-checksums.toml"
    invalid = recipe.read_text()
    for platform in tools[tool]["platforms"].values():
        invalid = invalid.replace(platform["checksum"], "sha256:" + "0" * 64)
    bad_recipe.write_text(invalid)
    bad_env = {**env, "CHRONO_CI_FIXED_PINS": str(bad_recipe)}
    rejected = subprocess.run(command, cwd=rendered, env=bad_env, capture_output=True, text=True)
    if rejected.returncode == 0 or "SHA-256 mismatch for " not in rejected.stderr:
        raise ValueError(f"expected a diagnostics checksum mismatch, got {rejected.returncode}: {rejected.stderr}")
    require_adoption("file", receipt.read_bytes(), "a rejected recipe changed the tool selection", fixed_receipt)
    subprocess.run(command, cwd=rendered, env={**bad_env, "CHRONO_TOOL_CHANNEL": "v" + version}, check=True)
    observed = tomllib.loads(receipt.read_text())
    error = "the exact override did not resolve the selected diagnostics release"
    require_adoption("exact-names", sorted(observed), error)
    require_adoption("exact-version", observed["chrono-diagnostics"][0], error, version)
    trace = subprocess.run(
        ["mise", "exec", "--", "chrono-diagnostics", "trace-events-v1", "--sink-only", "example"],
        input='"finish"\n"ok"\n', capture_output=True, text=True, cwd=rendered, env=env, check=True,
    )
    require_adoption("trace", trace.stdout.splitlines(),
                     "the installed diagnostics did not deliver its terminal reply")
    subprocess.run(command, cwd=rendered, env=env, check=True)
    selected = tomllib.loads(receipt.read_text())
    require_adoption("stable-names", sorted(selected), "the repository's tool choice was not preserved")
    stable = selected["chrono-diagnostics"][0]
    require_adoption("stable-version", stable, "expected a stable diagnostics release from the repository policy")
    checked = subprocess.run(
        ["mise", "exec", "--", "chrono-diagnostics", "--version"],
        capture_output=True, text=True, env=env, cwd=rendered, check=True,
    )
    require_adoption("checked-version", checked.stdout.strip(),
                     "the installed diagnostics did not report the resolved stable version", "chrono-diagnostics " + stable)
    print(f"Exercised exact diagnostics v{version}, then installed repository-selected stable v{stable}")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as destination:
        verify(Path(destination))
        install_diagnostics(Path(destination))
