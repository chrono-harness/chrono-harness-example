"""Exercise the example's fixed full policy using only independently installed releases."""
import hashlib
import shutil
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
env = {k: v for k, v in os.environ.items() if k not in ("GH_TOKEN", "GITHUB_TOKEN", "SSH_AUTH_SOCK")}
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
        if binary.name == "chrono-harness":
            shutil.copy2(target,directory / binary.name)
        else:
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

for params in [['--unit','example'],['--unit','harness'],['--collect']]:
    run(['.chrono-harness/bin/chrono-harness','check',*params],candidate,summary=True)
full=json.loads((state/'collection/check.json').read_bytes())
workflow=next(j['response']['outputs']['workflow'] for j in full['judges'] if j['id']=='workflow')
results=full['tests']
assert results['completion']['status']=='passed' and results['completion']['required_units']==['example','harness']
cert=(state/'integration.json').read_bytes();checksum=hashlib.sha256(cert).hexdigest()
assert workflow['mode']=='integration_run' and workflow['integration']['sha256']==checksum
assert json.loads(cert)['results_digest']
(stage/'collected-producer.json').write_bytes(cert)
current.update(run_kind='delivery',integration_evidence=checksum)
origin_file.write_text(json.dumps(current)+'\n')
run(['.chrono-harness/bin/chrono-harness','check'],candidate,summary=True)
actual=json.loads((state/'report.json').read_bytes())
wf=next(j['response']['outputs']['workflow'] for j in actual['judges'] if j['id']=='workflow')
assert actual['status'] in ('warn','pass') and wf['mode']=='delivery' and wf['integration']['sha256']==checksum
(stage/'verified.json').write_text(json.dumps(dict(candidate=tip,base=baseline,units=results['completion']['required_units'],collected_report=hashlib.sha256((state/'collection/check.json').read_bytes()).hexdigest(),certificate=checksum,delivery=hashlib.sha256((candidate/actual['report_path']).read_bytes()).hexdigest())))

import json,hashlib
def operation_receipts(root,full):
    completion=full['tests']['completion']
    assert full['tests']['executed']==[] and completion['required_units']==['example','harness']
    operations={}
    plans=json.loads((root/'.chrono-harness/FILEMAP.json').read_bytes())['execution_plans']
    for item in completion['reports']:
        raw=(root/item['path']).read_bytes()
        assert hashlib.sha256(raw).hexdigest()==item['sha256']
        unit=json.loads(raw)
        assert unit['runner']['sha256']==full['runner']['sha256']
        entries=unit['tests']['executed']
        assert all(op['status']=='passed' for op in entries)
        name=item['unit']
        assert unit['unit_evidence']['own']==['test:'+name]
        operations[name]=[op['operation'] for op in entries]
        assert operations[name]==plans['test:'+name]['operations']
    assert set(operations)=={'example','harness'}
    return operations


receipt=json.loads((stage/'verified.json').read_bytes())
assert full['runner']['sha256']==hashlib.sha256((candidate/'.chrono-harness/bin/chrono-harness').read_bytes()).hexdigest()
print('RUNNER_COLLECTION '+json.dumps(dict(receipt,runner=full['runner']['sha256'],operations=operation_receipts(candidate,full))))
