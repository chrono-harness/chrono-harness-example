"""Read the real released FILEMAP process, then query the same checkout."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import zlib

def digest(raw):
    return hashlib.sha256(raw).hexdigest()

stage=Path(sys.argv[1]).resolve()
root,=stage.glob("full-public-*/integration")
state=root/".chrono-harness/state"
report=json.loads((stage/"example-delivery.report.json").read_bytes())
row,=(j for j in report["judges"] if j["id"]=="filemap")
record=row["process"]
assert row["state"]=="executed" and record["owned_work_joined"] and record["exit_code"]==0
wire=zlib.decompress(bytes.fromhex(record["stdout_zlib_hex"]))
assert record["stdout_complete"] and len(wire)==record["stdout_length"] and digest(wire)==record["stdout_sha256"]
response=json.loads(wire)
assert response==row["response"] and response["judge_id"]=="filemap"
assert response["request_id"]==row["request_id"] and record["stdin_sha256"]==row["request_digest"]
outputs=response["outputs"]
impact=outputs["impact"]
assert impact==report["impact"] and impact["delta"]==report["delta"]
assert outputs["registration_view"] is not None
request=report["request"]
binary=root/".chrono-harness/bin/chrono-judge-filemap"
assert digest(binary.read_bytes())==row["binding"]["sha256"]==record["sha256"]
runner=root/".chrono-harness/bin/chrono-harness"
env=dict(record["environment"])
assert env["PATH"]==request["observations"]["environment"]["effective"]["PATH"]

def call(command,args,value,expected=0):
    sent=json.dumps(value,separators=(",",":"),ensure_ascii=False).encode()+b"\n"
    result=subprocess.run([command,*args],cwd=root,input=sent,capture_output=True,env=env,timeout=240)
    assert result.returncode==expected,(list(map(str,[command,*args])),result.returncode,result.stderr.decode(errors="replace")[-4000:],result.stdout[:1200])
    if expected:
        return result.stderr.decode()
    return json.loads(result.stdout)

base=report["base"]
candidate=report["candidate"]
endpoint=dict(config=request["config_path"],base=base,candidate=candidate)
plain=call(binary,["endpoint-tests"],endpoint)
scheduled=call(binary,["endpoint-tests"],dict(endpoint,scheduling=True))
for result in [plain,scheduled]:
    assert result["tests"]==impact["tests"] and result["retired_tests"]==impact["retired_tests"],result
assert not {"reached","changed_paths","git_facts"}.intersection(plain)
assert scheduled["changed_paths"]==[entry["path"] for entry in impact["delta"]]
assert scheduled["git_facts"]["processes"]
assert scheduled["reached"]==sorted(impact["closure"]["reached"])
scoped=call(runner,["git-facts-v1"],dict(mode="prepared-collection",config=request["config_path"],base=base,candidate=candidate,
    context=request["context"]["path"],scope=dict(kind="collect",manifest=".chrono-harness/state/collection/manifest.json"),judge="routes"))["Ok"]["request"]
assert scoped["base"]["commit"]==base and scoped["candidate"]["commit"]==candidate and scoped["scope"]["kind"]=="collect"
assert scoped["delta"]==impact["delta"]
assert call(runner,["judge-evidence-v1"],dict(operation="validate-request",request=scoped))=={"Ok":None}
collection=call(binary,["collection-tests-v1"],dict(request=scoped,migration=None))
assert collection["tests"]==impact["tests"] and collection["retired_tests"]==impact["retired_tests"],collection
assert collection["reached"]==scheduled["reached"] and "changed_paths" not in collection,collection
assert collection["git_facts"]["processes"]
wrong=dict(scoped,scope={"kind":"unit","unit":"harness"})
assert call(binary,["collection-tests-v1"],dict(request=wrong,migration=None),2).strip()=="FILEMAP collection requires this checkout and a collection scope"
summary=call(binary,["impact-summary"],impact)
assert summary["required_tests"]==[test["node"] for test in impact["required_tests"]]
assert summary["delta"]==impact["delta"] and summary["reached"]==scheduled["reached"]
cost_row, = (judge for judge in report["judges"] if judge["id"] == "cost")
cost_stdout = zlib.decompress(bytes.fromhex(cost_row["process"]["stdout_zlib_hex"]))
assert digest(cost_stdout) == cost_row["process"]["stdout_sha256"]
cost_response = json.loads(cost_stdout)
assert cost_response == cost_row["response"]
assert cost_response["request_id"] == cost_row["request_id"]
costs = cost_response["outputs"]["costs"]
assert costs["binding"]["base"] == base and costs["binding"]["candidate"] == candidate
assert costs["affected_tests"] == impact["tests"] and costs["retired_tests"] == impact["retired_tests"]

config = json.loads((root / request["config_path"]).read_bytes())
if "platforms" in config:
    platform = "macos-aarch64" if sys.platform == "darwin" else "linux-x86_64"
    config = json.loads((root / config["platforms"][platform]).read_bytes())
judges = json.loads((root / config["registries"]["judges"]).read_bytes())["judges"]
retained = call(runner, ["judge-evidence-v1"], dict(operation="retained-judges",
    request=request, bindings=judges, records=report["judges"], judge="cost"))
assert "Ok" in retained, retained
cost_request = retained["Ok"]["request"]
assert cost_request["request_id"] == cost_row["request_id"]
assert call(runner, ["judge-evidence-v1"], dict(operation="validate-request", request=cost_request)) == {"Ok":None}
query = dict(request=cost_request, protocol=config["protocol"])
prepared = call(binary, ["cost-data-v1"], query)
assert "Ok" in prepared["result"], prepared["result"]
assert prepared["result"]["Ok"]["impact"] == summary

# Exercise a plan-only change against the exact installed release using the same
# runner, registration provider and effective environment as the full output.
with tempfile.TemporaryDirectory(dir=stage, prefix="filemap-plan-") as location:
    probe = Path(location) / "host"
    def git(*args, cwd=probe):
        return subprocess.check_output(["/usr/bin/git", *args], cwd=cwd, env=env, text=True).strip()
    git("clone", "--quiet", "--no-checkout", str(root), str(probe), cwd=location)
    git("checkout", "--quiet", "--detach", candidate)
    installed = root / ".chrono-harness/bin"
    (probe / ".chrono-harness/bin").symlink_to(installed, target_is_directory=True)
    registry = probe / config["registries"]["filemap"]
    document = json.loads(registry.read_bytes())
    plan = document["execution_plans"]["test:example"]
    assert plan["operations"] == ["example.check"], plan
    plan["operations"].insert(0, "example.program")
    registry.write_text(json.dumps(document, ensure_ascii=False, indent=2) + "\n")
    git("add", "--", config["registries"]["filemap"])
    git("-c", "user.name=FILEMAP qualification", "-c", "user.email=filemap@example.invalid",
        "commit", "--quiet", "-m", "Exercise two registered operation owners")
    with_predecessor = git("rev-parse", "HEAD")
    # Each candidate checkout must agree with the request's candidate OID.
    cases = {}
    for direction, before, after in (("add", candidate, with_predecessor), ("remove", with_predecessor, candidate)):
        git("checkout", "--quiet", "--detach", after)
        query = dict(config=request["config_path"], base=before, candidate=after, scheduling=True)
        proc = subprocess.run([binary, "endpoint-tests"], cwd=probe, env=env,
            input=json.dumps(query).encode(), capture_output=True, timeout=240)
        assert proc.returncode == 0, (direction, proc.stderr[-2000:])
        result = json.loads(proc.stdout)
        assert not result["findings"] and result["changed_paths"] == [config["registries"]["filemap"]], result
        assert result["tests"] == ["test:example"] and not result["retired_tests"]
        assert {"script:example", "script:message", "test:example"}.issubset(result["reached"]), result["reached"]
        cases[direction] = dict(base=before, candidate=after, tests=result["tests"],
            reached=result["reached"], stdout_sha256=digest(proc.stdout))
print("FILEMAP_EVIDENCE "+json.dumps(dict(candidate=candidate,base=base,binary_sha256=row["binding"]["sha256"],
      plan_owners=cases,cost=dict(request_id=cost_row["request_id"],prepared=True,stdout_sha256=digest(cost_stdout)),
      formal=dict(request_id=row["request_id"],stdout_sha256=digest(wire),delta=len(impact["delta"]),workflow_mode=report["judges"][-1]["response"]["outputs"]["workflow"]["mode"]),
      schedule=dict(tests=scheduled["tests"],paths=len(scheduled["changed_paths"]),git_processes=len(scheduled["git_facts"]["processes"])),
      collect=dict(verified=True,request_id=scoped["request_id"],tests=collection["tests"],git_processes=len(collection["git_facts"]["processes"]))),sort_keys=True),flush=True)
