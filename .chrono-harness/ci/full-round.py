"""Supply the worktree context and checked-out endpoint snapshots to native CI."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

from host_decisions import accepted, require, rules

host = Path.cwd()
transfer = host / ".chrono-harness/startup"
bin_dir = host / ".chrono-harness/bin"
env = dict(os.environ)
env["PATH"] = str(bin_dir) + os.pathsep + env["PATH"]


def command(argv, cwd=host, input_bytes=None):
    result = subprocess.run(argv, cwd=cwd, env=env, input=input_bytes, capture_output=True)
    if result.returncode:
        import sys
        sys.stderr.buffer.write(result.stderr)
        raise RuntimeError(f"{argv[0]} returned {result.returncode}")
    return result.stdout


def api(repo, path):
    return command(["gh", "api", f"repos/{repo}/{path}"])


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def require_full(rule, observed, error, expected=None):
    require("full", rule, observed, error, expected)


def materialize(rel):
    path = Path(rel)
    error = f"unregistered snapshot location {rel}"
    require_full("snapshot-parent", ".." in path.parts, error)
    require_full("snapshot-prefix", path.parts, error)
    return path


def select_artifact(artifacts, name, candidate, base):
    live = [item for item in artifacts["artifacts"]
            if accepted("full", "live-name", item["name"], name)
            and accepted("full", "live-expired", item["expired"])]
    error = f"expected one live worktree context for {candidate} at {base}, found {len(live)}"
    require_full("live-count", len(live), error)
    require_full("page-limit", artifacts["total_count"], error)
    return live[0]


def produce():
    # The workflow token is provided only to this bootstrap action.
    repo = os.environ["GITHUB_REPOSITORY"]
    candidate = os.environ["GITHUB_SHA"]
    error = "automatic full input requires a submitted context for the integration push"
    require_full("event", os.environ["GITHUB_EVENT_NAME"], error)
    prefix = json.loads(rules("full")["branch-prefix"])
    require_full("branch-prefix", os.environ["GITHUB_REF"][:len(prefix)], error)
    base = command(["git", "ls-remote", "--exit-code", "origin", "refs/heads/dev"]).decode().split()[0]
    command(["git", "fetch", "--quiet", "--no-tags", "origin", base])
    name = json.loads(rules("full")["artifact-prefix"]) + f"{candidate}-{base}"
    artifacts = json.loads(api(repo, f"actions/artifacts?name={name}&per_page=100"))
    artifact = select_artifact(artifacts, name, candidate, base)
    run = json.loads(api(repo, f"actions/runs/{artifact['workflow_run']['id']}"))
    require_full("producer", [run[key] for key in ("path", "event", "head_branch", "status", "conclusion")],
                 "context was not submitted by the registered development workflow")
    raw_zip = api(repo, f"actions/artifacts/{artifact['id']}/zip")
    require_full("archive-digest", artifact["digest"], "original artifact digest differs",
                 "sha256:" + digest(raw_zip))
    with zipfile.ZipFile(io.BytesIO(raw_zip)) as archive:
        require_full("archive-members", archive.namelist(), "expected one original context")
        raw = archive.read("context.json")
    ctx = json.loads(raw)
    require_full("endpoints", (ctx["base"], ctx["candidate"], ctx["dev_tip"], ctx["branch_ref"]),
                 "submitted context differs from the native endpoint and branch",
                 (base, candidate, base, os.environ["GITHUB_REF_NAME"]))
    pair = materialize(ctx["retained_inputs"])
    # Secrets belong only to artifact acquisition. The installed input producer
    # records the business environment for the two actual checked-out endpoints.
    env.pop("GH_TOKEN", None)
    env.pop("GITHUB_TOKEN", None)
    env["CHRONO_CHECK_SOURCE"] = "ci"
    # Capture against the binary search path published for the remaining jobs.
    paths = Path(os.environ["GITHUB_PATH"]).read_text().splitlines()
    env["PATH"] = os.pathsep.join(paths[::-1] + [os.environ["PATH"]])
    # Both endpoint captures run against actual registered files and installations.
    with tempfile.TemporaryDirectory(dir=os.environ["RUNNER_TEMP"]) as temp:
        roots = {}
        for role, oid in (("base", base), ("candidate", candidate)):
            root = Path(temp) / role
            root.mkdir()
            command(["git", "init", "--quiet"], root)
            origin_url = command(["git", "remote", "get-url", "origin"]).decode().strip()
            command(["git", "fetch", "--quiet", "--depth=1", "--no-tags", origin_url, oid], root)
            command(["git", "checkout", "--quiet", "--detach", oid], root)
            endpoint_bins = root / ".chrono-harness/bin"
            endpoint_bins.mkdir(exist_ok=True)
            for tool in bin_dir.iterdir():
                (endpoint_bins / tool.name).symlink_to(tool.resolve(strict=True))
            (root / pair.parent).mkdir(exist_ok=True, parents=True)
            snapshot = str(pair) + "." + role
            command([bin_dir / "chrono-inputs", "capture", "--host-root", root, "--config",
                     ".chrono-harness/config.json", "--commit", oid, "--output", snapshot], root)
            roots[role] = root
        command([bin_dir / "chrono-inputs", "pair", "--host-root", roots["candidate"],
                 "--base-root", roots["base"], "--base-snapshot", str(pair) + ".base",
                 "--candidate-snapshot", str(pair) + ".candidate", "--output", str(pair)], roots["candidate"])
        transfer.mkdir(parents=True)
        (transfer / "context.json").write_bytes(raw)
        item = roots["candidate"] / pair
        (transfer / "pair.json").write_bytes(item.read_bytes())
        blobs = transfer / "blobs"
        blobs.mkdir()
        paired = json.loads(item.read_bytes())
        for endpoint in (paired["base"], paired["candidate"]):
            for identity in endpoint["files"].values():
                if "blob" in identity:
                    original = roots["candidate"] / materialize(identity["blob"])
                    target = blobs / identity["sha256"]
                    if not target.exists():
                        shutil.copyfile(original, target)
    binding = dict(run=os.environ["GITHUB_RUN_ID"], attempt=os.environ["GITHUB_RUN_ATTEMPT"],
                   submitted=artifact["id"], context=digest(raw), pair=digest((transfer / "pair.json").read_bytes()))
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        print("binding=" + json.dumps(binding, separators=(",", ":")), file=output)


def install(slot):
    binding = json.loads(os.environ["CHRONO_STARTUP_BINDING"])
    require_full("attempt", (binding["run"], binding["attempt"]),
                 "full input belongs to another native attempt",
                 (os.environ["GITHUB_RUN_ID"], os.environ["GITHUB_RUN_ATTEMPT"]))
    raw = (transfer / "context.json").read_bytes()
    pair_raw = (transfer / "pair.json").read_bytes()
    require_full("startup-digests", (digest(raw), digest(pair_raw)),
                 "full startup input differs from its detector receipt", (binding["context"], binding["pair"]))
    ctx = json.loads(raw)
    path = host / materialize(ctx["retained_inputs"])
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(pair_raw)
    for role, endpoint in json.loads(pair_raw).items():
        require_full("snapshot-commit", endpoint["commit"], f"snapshot differs from submitted {role}", ctx[role])
        for identity in endpoint["files"].values():
            if "blob" in identity:
                source = transfer / "blobs" / identity["sha256"]
                error = "retained snapshot blob differs"
                require_full("blob-digest", digest(source.read_bytes()), error, identity["sha256"])
                require_full("blob-length", source.stat().st_size, error, identity["length"])
                target = host / materialize(identity["blob"])
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, target)
    target = host / ".chrono-harness/state" / slot / "full.json"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(raw)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("slot", choices=json.loads(rules("full")["slots"]))
    args = parser.parse_args()
    if args.slot == "produce":
        produce()
    else:
        install(args.slot)
