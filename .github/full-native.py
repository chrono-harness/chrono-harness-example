"""Exercise the example's fixed full policy using only independently installed releases."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

seed = Path(sys.argv[1]).resolve()
stage = Path(sys.argv[2]).resolve()
root = Path(tempfile.mkdtemp(dir=stage, prefix="full-public-"))
origin = root / "origin.git"
base = root / "dev"
candidate = root / "integration"
binaries = seed / ".chrono-harness/bin"
baseline = sys.argv[3]
keys = ("PATH", "HOME", "TMPDIR", "RUSTUP_HOME", "CARGO_HOME", "MISE_DATA_DIR",
        "MISE_CACHE_DIR", "MISE_STATE_DIR", "MISE_TRUSTED_CONFIG_PATHS")
env = {name: os.environ[name] for name in keys if name in os.environ}
env.update(PATH=str(binaries) + os.pathsep + env["PATH"], CHRONO_AGENT_ID="full-release-consumer", CHRONO_CHECK_SOURCE="local")
git = "/usr/bin/git"

def run(program, cwd, *, summary=False):
    result = subprocess.run(program, cwd=cwd, env=env, capture_output=True, text=True, timeout=300)
    if result.returncode:
        print(result.stderr[-3000:], result.stdout[-3700:], file=sys.stderr)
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
print(f"base {baseline} candidate {tip} temporary host {root}", flush=True)
run([git, "clone", "--bare", "--no-local", seed, origin], root)
run([git, "update-ref", "refs/heads/dev", baseline], origin)
run([git, "clone", "-b", "dev", origin, base], root)
installed(base)
birth = json.loads(run([binaries / "chrono-worktree", "start", "--host-root", base, "--config", ".chrono-harness/worktree.json", "--path", candidate, "--kind", "integration", "--name", "public-full"], base))
assert birth["status"] == "created"
run([git, "fetch", seed, tip], candidate)
run([git, "merge", "--ff-only", tip], candidate)
installed(candidate)
assert head(base) == baseline and head(candidate) == tip
purpose = ".chrono-harness/state/inputs/" + str(time.time_ns())
for repo, endpoint in ((base, "base"), (candidate, "candidate")):
    run([binaries / "chrono-inputs", "capture", "--host-root", repo, "--config", ".chrono-harness/config.json", "--commit", head(repo), "--output", purpose + "-" + endpoint + ".json"], repo)
run([binaries / "chrono-inputs", "pair", "--host-root", candidate, "--base-root", base, "--base-snapshot", purpose + "-base.json", "--candidate-snapshot", purpose + "-candidate.json", "--output", purpose + "-pair.json"], candidate)
state = candidate / ".chrono-harness/state"
origin_file = state / "origin.json"
current = json.loads(origin_file.read_bytes())
current["retained_inputs"] = purpose + "-pair.json"
origin_file.write_text(json.dumps(current) + "\n")
for mode in ("integration_run", "delivery"):
    try:
        run([".chrono-harness/bin/chrono-harness", "check"], candidate, summary=True)
    finally:
        report_path = state / "report.json"
        if report_path.is_file():
            report = json.loads(report_path.read_bytes())
            print("actual findings", [(f["code"], f["message"][:220]) for f in report["findings"]], flush=True)
    assert report["status"] in ("pass", "warn"), report["status"]
    verdict = report["judges"][-1]["response"]["outputs"]["workflow"]
    assert report["base"] == baseline and report["candidate"] == tip and verdict["mode"] in (mode, "ordinary_delta")
    assert len(report["judges"]) == 7 and all(j["state"] == "executed" and j["exit_code"] == 0 for j in report["judges"])
    assert report["tests"]["executed"] and all(x["status"] == "passed" for x in report["tests"]["executed"])
    cert_sha = hashlib.sha256((state / "integration.json").read_bytes()).hexdigest()
    if mode == "integration_run":
        assert verdict["integration"]["sha256"] == cert_sha
    print(json.dumps({"mode": mode, "base": baseline, "candidate": tip, "tree": report["candidate_tree"], "report": hashlib.sha256((candidate / report["report_path"]).read_bytes()).hexdigest(), "certificate": cert_sha, "executed": len(report["judges"]), "completeness": verdict["input_completeness_proven"]}))
    if mode == "integration_run":
        current.update(run_kind="delivery", integration_evidence=cert_sha)
        origin_file.write_text(json.dumps(current) + "\n")

contexts = sorted((state / 'preparation').glob('local-context*.json'))
assert contexts, list((state / 'preparation').iterdir())
for context in contexts:
    raw = context.read_bytes()
    coordinates = json.loads(raw)
    if coordinates['run_kind'] == 'integration':
        break
else:
    raise RuntimeError('integration preparation context missing')
assert (coordinates['base'], coordinates['candidate']) == (baseline, tip)
profile = '.chrono-harness/config.json'
query = dict(operation='full-collect', base=baseline, candidate=tip, profile=profile,
             context=str(context.relative_to(candidate)),
             scope=dict(kind='collect', manifest='.chrono-harness/state/collection/manifest.json'))
judge = candidate / '.chrono-harness/bin/chrono-judge-ci'
digest = lambda raw: hashlib.sha256(raw).hexdigest()
assert digest(judge.read_bytes()) == sys.argv[4]


def observe(label, checked_query):
    sent = json.dumps(checked_query).encode()
    result = subprocess.run([judge, 'requirements-v1'], cwd=candidate, env=env,
                            input=sent, capture_output=True, timeout=200)
    result_prefix = stage / ('judge-ci-' + label)
    result_prefix.with_suffix('.stdin').write_bytes(sent)
    result_prefix.with_suffix('.stdout').write_bytes(result.stdout)
    result_prefix.with_suffix('.stderr').write_bytes(result.stderr)
    result_prefix.with_suffix('.exit').write_text(str(result.returncode) + '\n')
    print(label, result.returncode, result.stderr.decode()[:1600], flush=True)
    return result

first = observe('ordinary', query)
assert first.returncode == 0, first.stderr
selection = json.loads(first.stdout)
assert selection['required_units'] and selection['global_selected'], selection
bad = observe('wrong-scope', dict(query, scope=dict(kind='unit', unit='harness')))
assert bad.returncode == 2 and not bad.stdout and b'collection scope required' in bad.stderr, bad
restored = observe('restored', query)
assert restored.returncode == 0 and not restored.stderr, restored
again = json.loads(restored.stdout)
assert again['required_units'] == selection['required_units']
assert again['global_selected'] == selection['global_selected']
(stage / 'judge-ci-observed.json').write_text(json.dumps(dict(
    base=baseline, candidate=tip, judge_sha256=digest(judge.read_bytes()),
    native_context_sha256=digest(raw), selection=selection['global_selected'],
    required_units=selection['required_units'], exits=[first.returncode,bad.returncode,restored.returncode],
), indent=2) + '\n')
