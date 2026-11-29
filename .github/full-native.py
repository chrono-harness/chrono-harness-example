"""Exercise the example's fixed full policy using only independently installed releases."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import zlib

seed = Path(sys.argv[1]).resolve()
stage = Path(sys.argv[2]).resolve()
case = sys.argv[4]
expected_binary = sys.argv[5]
assert case in {"normal", "missing-operation", "language-mismatch", "recovered"}
root = Path(tempfile.mkdtemp(dir=stage, prefix="full-" + case + "-"))
origin = root / "origin.git"
base = root / "dev"
candidate = root / "integration"
binaries = seed / ".chrono-harness/bin"
baseline = sys.argv[3]
env = {key: os.environ[key] for key in ("PATH", "HOME", "TMPDIR", "RUSTUP_HOME", "CARGO_HOME", "MISE_DATA_DIR", "MISE_CACHE_DIR", "MISE_STATE_DIR", "MISE_TRUSTED_CONFIG_PATHS") if key in os.environ}
env.update(PATH=str(binaries) + os.pathsep + env["PATH"], CHRONO_AGENT_ID="full-release-consumer", CHRONO_CHECK_SOURCE="local")
git = "/usr/bin/git"

def run(program, cwd, *, summary=False):
    result = subprocess.run(program, cwd=cwd, env=env, capture_output=True, text=True, timeout=300)
    if result.returncode:
        for line in result.stdout.splitlines():
            if line.startswith(("error | ", "Original report: ", "check: ")):
                print(line, file=sys.stderr)
                if line.startswith("Original report: "):
                    report = cwd / line.removeprefix("Original report: ")
                    (stage / "example-rejected.report.json").write_bytes(report.read_bytes())
        print(result.stderr[-3000:], file=sys.stderr)
        raise RuntimeError(f"{program[0]} returned {result.returncode}")
    if summary:
        print(result.stdout[-1500:], flush=True)
    return result.stdout

def installed(repo):
    directory = repo / ".chrono-harness/bin"
    directory.mkdir(exist_ok=True)
    for binary in binaries.iterdir():
        target = binary.resolve(strict=True)
        assert seed not in target.parents and candidate not in target.parents
        (directory / binary.name).symlink_to(target)
    (repo / ".chrono-harness/state/inputs").mkdir(parents=True, exist_ok=True)

def head(repo):
    return run([git, "rev-parse", "HEAD"], repo).strip()

tip = head(seed)
print(f"base {baseline} candidate {tip} case {case}", flush=True)
run([git, "init", "--bare", origin], root)
upstream = "https://github.com/chrono-harness/chrono-harness-example.git"
run([git, "fetch", "--no-tags", upstream, baseline, tip], origin)
run([git, "update-ref", "refs/heads/seed", tip], origin)
run([git, "update-ref", "refs/heads/dev", baseline], origin)
run([git, "clone", "-b", "dev", origin, base], root)
installed(base)
birth = json.loads(run([binaries / "chrono-worktree", "start", "--host-root", base, "--config", ".chrono-harness/worktree.json", "--path", candidate, "--kind", "integration", "--name", "public-full"], base))
assert birth["status"] == "created"
run([git, "fetch", origin, tip], candidate)
run([git, "merge", "--ff-only", tip], candidate)
installed(candidate)
assert head(base) == baseline and head(candidate) == tip
declared_tip = tip
if case in {"missing-operation", "language-mismatch"}:
    path = candidate / ".chrono-harness/projects.json"
    registry = json.loads(path.read_bytes())
    harness, = (row for row in registry["scripts"] if row["id"] == "harness")
    helpers = harness["assertion_helpers"]["test:harness"]
    assert helpers == ["installer.check-location"]
    changes = [path]
    if case == "language-mismatch":
        installer, = (row for row in registry["scripts"] if row["id"] == "installer")
        assert installer["language"] == "shell" and harness["language"] == "python"
        installer["language"] = harness["language"] = "rust"
        example, = (row for row in registry["scripts"] if row["id"] == "example")
        method = harness["actions"].pop("verify-storage")
        assert method["operation"] == "verify.installer-storage"
        example["actions"]["verify-storage"] = method
        helpers.append(method["operation"])
    else:
        helpers.append("example.check")
    path.write_text(json.dumps(registry, ensure_ascii=False, indent=2) + "\n")
    run([git, "add", "--", *changes], candidate)
    run([git, "-c", "user.name=Chrono Harness acceptance", "-c", "user.email=acceptance@localhost",
         "commit", "-qm", f"test(full): qualify helper rejection for {case}"], candidate)
    tip = head(candidate)
purpose = ".chrono-harness/state/inputs/" + str(time.time_ns())
for repo, endpoint in ((base, "base"), (candidate, "candidate")):
    run([binaries / "chrono-inputs", "capture", "--host-root", repo, "--config", ".chrono-harness/config.json", "--commit", head(repo), "--output", purpose + "-" + endpoint + ".json"], repo)
run([binaries / "chrono-inputs", "pair", "--host-root", candidate, "--base-root", base, "--base-snapshot", purpose + "-base.json", "--candidate-snapshot", purpose + "-candidate.json", "--output", purpose + "-pair.json"], candidate)
state = candidate / ".chrono-harness/state"
origin_file = state / "origin.json"
current = json.loads(origin_file.read_bytes())
current["retained_inputs"] = purpose + "-pair.json"
origin_file.write_text(json.dumps(current) + "\n")
def sha(raw):
    return hashlib.sha256(raw).hexdigest()

def read_report(output):
    reports = [line.removeprefix("Original report: ") for line in output.splitlines()
               if line.startswith("Original report: ")]
    assert reports, output[-2400:]
    path = (candidate / reports[-1]).resolve()
    assert path.is_relative_to(state)
    raw = path.read_bytes()
    report = json.loads(raw)
    assert report["base"] == baseline and report["candidate"] == tip
    projects, = [row for row in report["judges"] if row["id"] == "projects"]
    if "process" not in projects:
        (stage / ("projects-" + case + "-upstream-original.json")).write_bytes(raw)
        prior = [(item["id"], item.get("state"), (item.get("response") or {}).get("findings"))
                 for item in report["judges"]]
        raise AssertionError(("projects was not reached", prior))
    process = projects["process"]
    binary = candidate / ".chrono-harness/bin/chrono-judge-projects"
    assert sha(binary.read_bytes()) == expected_binary
    assert process["sha256"] == projects["binding"]["sha256"] == expected_binary
    assert projects["state"] == "executed" and process["owned_work_joined"]
    assert process["stdout_complete"] and process["stdin_sha256"] == projects["request_digest"]
    wire = zlib.decompress(bytes.fromhex(process["stdout_zlib_hex"]))
    assert len(wire) == process["stdout_length"] and sha(wire) == process["stdout_sha256"]
    response = json.loads(wire)
    assert response == projects["response"] and response["request_id"] == projects["request_id"]
    expected_status, expected_exit = ("fail", 1) if case in {"missing-operation", "language-mismatch"} else ("pass", 0)
    assert (response["status"], process["exit_code"]) == (expected_status, expected_exit)
    assert (response["protocol"], response["judge_id"]) == ("chrono-judge/v1", "projects")
    facts = response["outputs"]["git_facts"]
    assert facts["schema"] == "chrono-git-facts/v2" and facts["processes"], facts.keys()
    assert facts["binding"] == report["git_facts"]["binding"]
    return raw, report, projects, response, wire

def write_result(rows):
    path = stage / ("projects-" + case + ".json")
    path.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n")
    print("PROJECTS_EVIDENCE " + json.dumps(rows, ensure_ascii=False), flush=True)

observations = []
modes = ("integration_run",) if case in {"missing-operation", "language-mismatch"} else ("integration_run", "delivery")
for mode in modes:
    check = subprocess.run([".chrono-harness/bin/chrono-harness", "check"], cwd=candidate,
                           env=env, capture_output=True, text=True, timeout=300)
    if case in {"missing-operation", "language-mismatch"}:
        (stage / ("projects-" + case + ".stdout")).write_text(check.stdout)
        (stage / ("projects-" + case + ".stderr")).write_text(check.stderr)
    raw, report, projects, response, wire = read_report(check.stdout)
    row = dict(base=baseline, candidate=tip, declared_candidate=declared_tip, mode=mode,
               exit=check.returncode, report_status=report["status"], report_sha256=sha(raw),
               projects_request=projects["request_id"], projects_request_sha256=projects["request_digest"],
               projects_stdout_sha256=sha(wire), projects_status=response["status"],
               binary_sha256=expected_binary, findings=response["findings"],
               projects_protocol=response["protocol"], projects_judge=response["judge_id"],
               projects_process_exit=projects["process"]["exit_code"],
               git_facts_sha256=sha(json.dumps(response["outputs"]["git_facts"], sort_keys=True,
                   separators=(",", ":")).encode()),
               git_facts_processes=len(response["outputs"]["git_facts"]["processes"]))
    if case in {"missing-operation", "language-mismatch"}:
        rejected = "E_TEST_BINDING: test:harness assertion helper example.check is absent from its registered execution plan"
        if case == "language-mismatch":
            rejected = 'E_TEST_LANGUAGE: script:installer declares "rust", but test:harness executed assertion helper script:example ("python"), operation verify.installer-storage, argv='
        assert check.returncode == 2 and response["status"] == "fail", row
        finding = response["findings"][0]
        assert finding["message"].startswith(rejected), row
        assert finding["code"] == rejected.split(":", 1)[0] and finding["level"] == "error", row
        if case == "language-mismatch":
            actual, = [op["receipt"] for op in report["tests"]["executed"] if op["operation"] == "verify.installer-storage"]
            assert actual["process"]["exit_code"] == 0
            assert "receipt=" + actual["digest"] in finding["message"]
            row.update(rejected_receipt=actual["digest"], rejected_method=actual["method"], rejected_plan=actual["plan"])
    else:
        assert check.returncode == 0 and response["status"] == "pass" and not response["findings"], row
        plans, = [r["response"]["outputs"]["execution_plan"] for r in report["judges"]
                  if r["id"] == "routes"]
        selected = sorted(plans["selected"])
        registry = json.loads((candidate / ".chrono-harness/projects.json").read_bytes())
        expected = {(test, operation) for group in ("projects", "scripts")
                    for binding in registry[group]
                    for test, operations in binding.get("assertion_helpers", {}).items()
                    if test in selected for operation in operations}
        helpers = response["outputs"]["assertion_helpers"]
        bindings = [(row["test"], row["operation"]) for row in helpers]
        print(json.dumps(dict(impact=report["impact"]["tests"], selected=selected,
                              helpers=bindings, case=case, mode=mode)), flush=True)
        assert ("test:harness", "installer.check-location") in expected
        assert len(bindings) == len(expected) and set(bindings) == expected
        for result in helpers:
            name = result["operation"]
            recorded, = [op for op in report["tests"]["executed"] if op["operation"] == name]
            receipt = recorded["receipt"]
            assert recorded["status"] == "passed" and receipt["plan"] == plans["identity"]
            assert name in plans["selected"][result["test"]]["operations"]
            assert name == receipt["operation"] and result["receipt"] == receipt["digest"]
            assert result["method"] == receipt["method"] and receipt["process"]["exit_code"] == 0
        helper, = [h for h in helpers if h["test"] == "test:harness" and h["operation"] == "installer.check-location"]
        assert (helper["production"], helper["owner"], helper["language"]) == ("script:installer", "script:harness", "python")
        verdict = report["judges"][-1]["response"]["outputs"]["workflow"]
        row.update(helper=helper, helpers=helpers, operation_exit=0, plan=plans["identity"],
                   selected=selected, impact_tests=report["impact"]["tests"],
                   operations=plans["selected"]["test:harness"]["operations"],
                   workflow_mode=verdict["mode"])
        if mode == "integration_run":
            cert_sha = sha((state / "integration.json").read_bytes())
            assert verdict["integration"]["sha256"] == cert_sha
            current.update(run_kind="delivery", integration_evidence=cert_sha)
            origin_file.write_text(json.dumps(current) + "\n")
            row["certificate_sha256"] = cert_sha
        else:
            assert verdict["mode"] == ("delivery" if verdict["integration_required"] else "ordinary_delta")
    observations.append(row)
write_result(observations)
