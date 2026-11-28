"""Read the real released FILEMAP process, then query the same checkout."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys
import zlib

def digest(raw):
    return hashlib.sha256(raw).hexdigest()

stage=Path(sys.argv[1]).resolve()
root,=stage.glob("full-public-*/integration")
state=root/".chrono-harness/state"
report=json.loads((state/"report.json").read_bytes())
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

# Rebind only a negative control derived from the verified original. Ask the
# installed runner to validate the new encoding before interpreting the error.
def canonical_request(value):
    if isinstance(value, dict):
        names = sorted(value, key=lambda key: key.encode("utf-16be"))
        return "{" + ",".join(canonical_request(key) + ":" + canonical_request(value[key]) for key in names) + "}"
    if isinstance(value, list):
        return "[" + ",".join(map(canonical_request, value)) + "]"
    if type(value) is int:
        assert abs(value) <= 2**53
    assert type(value) in (str, int, bool, type(None)), type(value)
    return json.dumps(value, ensure_ascii=False, separators=(",",":"))
def reseal(req):
    content = {key:value for key,value in req.items() if key != "request_id"}
    return dict(content,request_id=digest(canonical_request(content).encode()))
assert reseal(cost_request)["request_id"] == cost_request["request_id"]
conflicting = dict(impact, limits=[*impact["limits"], "conflicting earlier impact"])
conflict_request = reseal(dict(cost_request, prior_results=[*cost_request["prior_results"],
    dict(response, outputs=dict(response["outputs"], impact=conflicting))]))
assert call(runner, ["judge-evidence-v1"], dict(operation="validate-request", request=conflict_request)) == {"Ok":None}
rejected = call(binary, ["cost-data-v1"], dict(query,request=conflict_request))
assert rejected["result"] == {"Err":"E_IMPACT: missing or conflicting bound FILEMAP output"}, rejected["result"]
assert call(binary, ["cost-data-v1"], query)["result"] == prepared["result"]
# The example registers the aggregate job on Ubuntu.
canonical = {}
if sys.platform.startswith("linux"):
    for name, args in (("example", ["--unit", "example"]), ("harness", ["--unit", "harness"]), ("collect", ["--collect"])):
        result = subprocess.run([runner, "check", *args], cwd=root, env=dict(env, CHRONO_AGENT_ID="full-release-consumer"),
                                capture_output=True, timeout=300)
        text = result.stdout.decode(errors="replace")
        error = result.stderr.decode(errors="replace")
        print("FILEMAP_CANONICAL " + json.dumps(dict(step=name, exit=result.returncode, stdout=text, stderr=error)), flush=True)
        if result.returncode:
            canonical[name] = {"exit": result.returncode, "error": error or text}
            break
        line, = [line for line in text.splitlines() if line.startswith("Original report: ")]
        original = root / line.removeprefix("Original report: ")
        canonical[name] = {"exit": 0, "sha256": digest(original.read_bytes())}
print("FILEMAP_EVIDENCE "+json.dumps(dict(candidate=candidate,base=base,binary_sha256=row["binding"]["sha256"],
      canonical=canonical,cost=dict(request_id=cost_row["request_id"],prepared=True,conflict=rejected["result"]["Err"],restored=True,stdout_sha256=digest(cost_stdout)),formal=dict(request_id=row["request_id"],stdout_sha256=digest(wire),delta=len(impact["delta"])),
      schedule=dict(tests=scheduled["tests"],paths=len(scheduled["changed_paths"]),git_processes=len(scheduled["git_facts"]["processes"])),
      collect=dict(verified=True,request_id=scoped["request_id"],tests=collection["tests"],git_processes=len(collection["git_facts"]["processes"]))),sort_keys=True),flush=True)
