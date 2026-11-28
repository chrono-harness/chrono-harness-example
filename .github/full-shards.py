"""Run the existing full unit and collection entry points and project their receipt fields."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


stage = Path(sys.argv[1]).resolve()
seed = Path(sys.argv[2]).resolve()
root, = stage.glob("full-public-*/integration")
state = root / ".chrono-harness/state"
bins = root / ".chrono-harness/bin"
allowed = ("HOME", "PATH", "TMPDIR", "LANG", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN")
env = {name: os.environ[name] for name in allowed if name in os.environ}
env["PATH"] = str(seed / ".chrono-harness/bin") + os.pathsep + env["PATH"]
env["CHRONO_CHECK_SOURCE"] = "local"
env["CHRONO_AGENT_ID"] = "full-release-consumer"


def selected(report, expression):
    return json.loads(subprocess.check_output(["jq", "-c", expression, report], env=env))


def check(*args):
    status = subprocess.run([bins / "chrono-harness", "check", *args], cwd=root, env=env,
                            capture_output=True, timeout=300)
    assert status.returncode == 0, (args, status.returncode, status.stdout[-1200:], status.stderr[-1000:])


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


request_fields = "{candidate, units:.request.observations.execution_units, install:(.judges[]|select(.id==\"registration\")|.process.sha256)}"
original = selected(state / "report.json", request_fields)
units = original["units"]
assert original["install"] == sha(bins / "chrono-judge-registration")

for unit in sorted(units["units"]):
    check("--unit", unit)
check("--collect")

fields = '{candidate,status,selected:.tests.selected,reports:[.tests.completion.reports[]|{unit,sha256,request_digest}],registration:(.judges[]|select(.id=="registration")|{status:.response.status,process_sha256:.process.sha256})}'
aggregate = selected(root / units["report_path"], fields)
assert aggregate["candidate"] == original["candidate"]
assert aggregate["status"] in ("pass", "warn")
assert aggregate["registration"]["status"] in ("pass", "warn")
assert aggregate["registration"]["process_sha256"] == original["install"]
assert {item["unit"] for item in aggregate["reports"]} == {"example", "harness"}
assert all(item["sha256"] and item["request_digest"] for item in aggregate["reports"])
(stage / "full-shards.json").write_text(json.dumps(aggregate, indent=2) + "\n")
