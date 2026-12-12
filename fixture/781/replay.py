"""Release qualification for the historical public command and the selected Rust build."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

original, candidate, dest = map(Path, sys.argv[1:])
entry = Path(".chrono-harness/ci/check-install-location.py")
cases = [
    [], ["-v"], ["-v", "InstallLocation.test_storage_stays_outside_checkout"],
    ["-v", "InstallLocation.test_missing_manager_selects_hosted_platform"],
    ["-v", "InstallLocation.test_rust_scope_and_links"], ["-v", "Adoption.test_policy_observations"],
    ["-v", "InstallLocation"], ["-v", "Adoption"], ["-k", "missing_manager"],
    ["-k", "not_a_test"], ["NotARealTest"], ["--help"],
]

def run(root, args):
    output = subprocess.run([sys.executable, "-B", entry, *args],cwd=root,capture_output=True)
    return dict(exit=output.returncode, stdout=output.stdout.decode(), stderr=output.stderr.decode())

def normal(stream):
    return re.sub(r"(?m)^(Ran [0-9]+ tests? in )[0-9.]+s$",r"\1<duration>s",stream)

records=[]
for args in cases:
    old,new=run(original,args),run(candidate,args)
    matches = old["exit"] == new["exit"] and all(normal(old[k]) == normal(new[k]) for k in ["stderr","stdout"])
    records.append(dict(args=args,original=old,candidate=new,matches=matches))
dest.write_text(json.dumps(dict(python=sys.version,tests=records),indent=2))
failed=[x["args"] for x in records if not x["matches"]]
print(len(records)-len(failed),"of",len(records),"matched",sys.version,failed)
sys.exit(bool(failed))
