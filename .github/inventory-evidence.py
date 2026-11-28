"""Compare the full consumer's actual records to the interpreted registration response."""
from pathlib import Path
from hashlib import sha256
import json
import sys

stage = Path(sys.argv[1])
report = json.loads((stage/"example-delivery.report.json").read_bytes())
judges = {j["id"]:j for j in report["judges"]}
filemap = judges["filemap"]
impacts = [filemap["response"]["outputs"]["impact"],
           judges["routes"]["response"]["outputs"]["impact"], report["impact"]]
records = impacts[0]["records"]
assert records == impacts[1]["records"] == impacts[2]["records"]
view = filemap["response"]["outputs"]["registration_view"]
cost_count = {}
owner_count = {}
for side in ("base", "candidate"):
    documents = view[side]
    files = documents[".chrono-harness/FILEMAP.json"]
    projects = documents[".chrono-harness/projects.json"]
    escape = lambda name: name.replace("~", "~0").replace("/", "~1")
    for model in files["cost_models"]:
        name = "/records/filemap/cost_models/" + escape(model)
        expected = {"file:"+row["path"] for row in files["files"] if row["cost"] == model}
        expected |= {"test:"+row["test"] for row in files["test_costs"] if row["cost"] == model}
        assert records[name][side]["targets"] == sorted(expected), (side, name, records[name][side], expected)
        cost_count.setdefault(model,{})[side] = len(expected)
    for owner in projects["owners"]:
        name = "/records/projects/owners/" + escape(owner)
        expected = {"file:"+row["path"] for row in files["files"] if row["owner"] == owner}
        assert records[name][side]["targets"] == sorted(expected), (side, name, records[name][side], expected)
        owner_count.setdefault(owner,{})[side] = len(expected)
assert cost_count and owner_count
process = filemap["process"]
assert process["exit_code"] == 0 and process["owned_work_joined"]
print("INVENTORY_EVIDENCE "+json.dumps(dict(
    base=report["base"],candidate=report["candidate"],cost=cost_count,owners=owner_count,
    records=len(records), records_sha256=sha256(json.dumps(records,sort_keys=True).encode()).hexdigest(),
    binary=process["sha256"], request_id=filemap["request_id"], impact_copies=3,
), sort_keys=True), flush=True)
