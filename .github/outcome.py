"""Check business fields from the current full host and the installed registration judge."""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

stage = Path(sys.argv[1]).resolve()
root, = [p for p in stage.glob("full-public-*/integration") if (p / ".chrono-harness/state/report.json").is_file()]
bins = root / ".chrono-harness/bin"
process_env = {k: os.environ[k] for k in ("HOME", "TMPDIR", "LANG", "SYSTEMROOT") if k in os.environ}
process_env["PATH"] = str(bins) + os.pathsep + os.environ["PATH"]

# Project only request inputs, expected identities and the original command outcome.
# The environment, process streams and diagnostics are outside this receipt.
report_path = root / ".chrono-harness/state/report.json"
fields = '{candidate,request, registration: (.judges[] | select(.id=="registration") | {response:{status:.response.status},process:{stdin_sha256:.process.stdin_sha256,sha256:.process.sha256,exit_code:.process.exit_code}})}'
report = json.loads(subprocess.check_output(["jq", "-c", fields, report_path]))
def packed(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()

def sha(raw):
    return hashlib.sha256(raw).hexdigest()

judge = bins / "chrono-judge-registration"
proc = report["registration"]["process"]
request = report["request"]
assert sha(packed(request)) == proc["stdin_sha256"]
assert sha(judge.read_bytes()) == proc["sha256"]
assert (report["registration"]["response"]["status"], proc["exit_code"]) == ("pass",0)
def check(value, status, exit_code, code):
    args = [judge, "--protocol", "chrono-judge/v1"]
    result = subprocess.run(args, cwd=root, env=process_env, input=packed(value), capture_output=True)
    reply = json.loads(result.stdout)
    actual_codes = [r["code"] for r in reply["findings"]]
    assert (reply["request_id"], reply["status"], result.returncode, actual_codes)==(value["request_id"], status, exit_code, [code] if code else []), (reply["status"], result.returncode, actual_codes)
    return dict(status=status,exit=exit_code,findings=actual_codes)
def changed(field, key, value):
    out=copy.deepcopy(request)
    out[field][key]=value
    out.pop("request_id")
    out["request_id"]=sha(packed(out))
    return out

outcomes={}
outcomes["ordinary"]=check(request,"pass",0,None)
outcomes["registry"]=check(changed("registries","digest","0"*64),"error",2,"E_IDENTITY")
# A real extra file is observed by Git in this isolated qualification checkout.
# Preserve the bound request and report what the judge actually returns on the drift.
marker=root/"registration-outcome-untracked"
with marker.open("xb") as stream:stream.write(b"qualification\n")
try:
    result=subprocess.run([judge,"--protocol","chrono-judge/v1"],cwd=root,env=process_env,input=packed(request),capture_output=True)
    reply=json.loads(result.stdout); codes=[x["code"] for x in reply["findings"]]
    assert reply["request_id"]==request["request_id"] and (reply["status"],result.returncode) ==("error",2) and codes==["E_IDENTITY","E_SNAPSHOT_DIRTY"], (reply["status"],result.returncode,codes)
    outcomes["observed_drift"]=dict(status=reply["status"],exit=result.returncode,findings=codes)
    reported=changed("checkout","untracked",sorted(request["checkout"]["untracked"]+[marker.name]))
    outcomes["observed_dirty"]=check(reported,"fail",1,"E_SNAPSHOT_DIRTY")
finally:marker.unlink()
outcomes["recovered"]=check(request,"pass",0,None)
print(json.dumps(dict(candidate=report["candidate"],judge=proc["sha256"],observations=outcomes),sort_keys=True))
