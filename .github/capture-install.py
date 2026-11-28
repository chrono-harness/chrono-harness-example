"""Exercise the installed registration judge with the example's real capture inputs."""

import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys


root, evidence = (Path(arg).resolve() for arg in sys.argv[1:])
evidence.mkdir(parents=True, exist_ok=True)
entry = ".chrono-harness/config.json"
bins = root / ".chrono-harness/bin"
git = ["/usr/bin/git", "-C", str(root)]
program = bins / "chrono-judge-registration"
allowed = ("HOME", "PATH", "TMPDIR", "LANG", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN")
env = {name: os.environ[name] for name in allowed if name in os.environ}
env["PATH"] = str(bins) + os.pathsep + env["PATH"]


def show(path):
    return json.loads(subprocess.check_output([*git, "show", f"HEAD:{path}"], env=env))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


coordinate = {
    ("Darwin", "arm64"): "macos-aarch64",
    ("Linux", "x86_64"): "linux-x86_64",
}[platform.system(), platform.machine()]
effective = show(entry)["platforms"][coordinate]
config = show(effective)
docs = {path: show(path) for path in [entry, effective, *config["registries"].values()]}
verus, = (item for item in config["environment"]["inputs"] if item["id"] == "verus-executable")
assert verus["presence"] == "present"
link = root / verus["location"]
real_target = link.resolve(strict=True)
assert link.is_symlink() and root not in real_target.parents
assert digest(real_target) == verus["sha256"]
request = json.dumps({"config": entry, "documents": docs, "unit": None}).encode()
(evidence / "request.json").write_bytes(request)
target_ref = os.readlink(link)


def capture(label, error):
    result = subprocess.run([program, "capture-plan-v1"], cwd=root, env=env, input=request, capture_output=True)
    (evidence / f"{label}.stdout").write_bytes(result.stdout)
    (evidence / f"{label}.stderr").write_bytes(result.stderr)
    (evidence / f"{label}.exit").write_text(f"{result.returncode}\n")
    if error is None:
        assert result.returncode == 0, result.stderr
        reply = json.loads(result.stdout)
        assert reply["effective_config"] == effective and verus["id"] in reply["required"]
        assert Path(reply["installed_paths"][verus["id"]]) == real_target
        return {"exit": 0, "selected": verus["id"]}
    assert result.returncode == 2 and result.stderr.startswith(error.encode()), result.stderr
    return {"exit": 2, "diagnostic": error}


rows = {"normal": capture("normal", None)}
inside = bins / "registration-local-input-probe"
outside = evidence / "different-verus-bytes"
with outside.open("xb") as stream:
    stream.write(b"qualification input with a different digest\n")
assert not inside.exists()
inside.write_bytes(b"qualification input within checkout\n")
try:
    link.unlink()
    link.symlink_to(inside)
    rows["inside_checkout"] = capture("inside_checkout", "E_INPUT_PATH:")
    link.unlink()
    link.symlink_to(outside)
    rows["different_digest"] = capture("different_digest", "E_INPUT_IDENTITY:")
finally:
    link.unlink(missing_ok=True)
    link.symlink_to(target_ref)
    inside.unlink()
rows["restored"] = capture("restored", None)
oid = subprocess.check_output([*git, "rev-parse", "HEAD"], env=env, text=True).strip()
result = {"candidate": oid, "platform": coordinate, "judge_sha256": digest(program),
          "input_sha256": digest(real_target), "observations": rows}
(evidence / "result.json").write_text(json.dumps(result, indent=2) + "\n")
print(json.dumps(result, sort_keys=True))
