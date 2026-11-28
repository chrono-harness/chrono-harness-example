"""Exercise the installer without downloading any tools."""
import hashlib
import json
import os
import resource
import runpy
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from host_decisions import projection, require


INSTALLER = Path(__file__).resolve().with_name("install.sh")


class InstallLocation(unittest.TestCase):
    def test_storage_stays_outside_checkout(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            checkout = root / "checkout"
            checkout.mkdir()
            outside = root / "external tools"
            outside.mkdir()
            # The installer runs its path checks with this test action's registered Python.
            (root / "python3").symlink_to(sys.executable)
            stub = root / "mise"
            stub.write_text(
                '#!/bin/sh\n'
                'case "$1" in\n'
                ' install) printf "%s" "$MISE_DATA_DIR" > "$INSTALL_CALLS";;\n'
                ' which) printf "%s/%s\\n" "$MISE_DATA_DIR" "$2";;\n'
                ' *) exit 1;;\n'
                'esac\n'
            )
            stub.chmod(0o755)
            log = root / "calls"
            env = {"HOME": str(root), "PATH": f"{root}{os.pathsep}{os.defpath}",
                   "INSTALL_CALLS": str(log)}
            alias = root / "points-inside"
            alias.symlink_to(checkout, target_is_directory=True)
            inner = checkout / "tools"

            def install(**settings):
                return subprocess.run(["/bin/sh", INSTALLER], cwd=checkout,
                                      env={**env, **settings}, capture_output=True)

            for key in ("CHRONO_EXAMPLE_INSTALL_ROOT", "MISE_DATA_DIR", "XDG_DATA_HOME",
                        "MISE_INSTALLS_DIR", "MISE_INSTALL_STORE_DIR", "MISE_DOWNLOADS_DIR"):
                with self.subTest(variable=key):
                    result = install(**{key: str(alias / "tools")})
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertFalse(inner.exists())
                    self.assertFalse(log.exists())

            result = install(MISE_DATA_DIR=str(inner), CHRONO_EXAMPLE_INSTALL_ROOT=str(outside))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(log.read_text(), str(outside))
            self.assertEqual((checkout / ".chrono-harness/bin/chrono-worktree").readlink(),
                             outside / "chrono-worktree")
            self.assertFalse(inner.exists())

            link = checkout / ".chrono-harness/bin/chrono-worktree"
            inode = link.lstat().st_ino
            result = install(CHRONO_EXAMPLE_INSTALL_ROOT=str(outside))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(link.lstat().st_ino, inode)
            link.unlink()
            link.symlink_to(root / "old")
            result = install(CHRONO_EXAMPLE_INSTALL_ROOT=str(outside))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(link.readlink(), outside / "chrono-worktree")

            link.unlink()
            link.mkdir()
            result = install(CHRONO_EXAMPLE_INSTALL_ROOT=str(outside))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((link / "chrono-worktree").readlink(), outside / "chrono-worktree")


class FullStartup(unittest.TestCase):
    def test_policy_observations(self):
        for rule, observed, expected in json.loads(projection("full_examples")):
            with self.subTest(rule=rule, observed=observed):
                if expected:
                    require("full", rule, observed, rule)
                else:
                    with self.assertRaisesRegex(ValueError, rule):
                        require("full", rule, observed, rule)

    def test_selects_one_live_original_from_complete_page(self):
        select = runpy.run_path(str(INSTALLER.with_name("full-round.py")))["select_artifact"]
        original = {"id": 1, "name": "artifact", "expired": False}
        removed = {"id": 2, "name": "artifact", "expired": True}
        unrelated = {"id": 3, "name": "other", "expired": False}
        for candidates, total, count in (
            ([removed, unrelated], 2, 0),
            ([original, original], 2, 2),
            ([original], 101, 1),
        ):
            with self.subTest(total=total, count=count):
                with self.assertRaisesRegex(ValueError, f"found {count}"):
                    select({"artifacts": candidates, "total_count": total}, "artifact", "head", "base")
        page = {"artifacts": [original, removed, unrelated], "total_count": 100}
        self.assertIs(select(page, "artifact", "head", "base"), original)

    def test_startup_slots_reject_wrong_originals_then_recover(self):
        install = runpy.run_path(str(INSTALLER.with_name("full-round.py")))["install"]
        raw_blob = b"original bytes"
        sha = hashlib.sha256(raw_blob).hexdigest()
        pair_path = ".chrono-harness/state/inputs/pair.json"
        blob_path = ".chrono-harness/state/inputs/blob"
        context = json.dumps({"base": "a", "candidate": "b", "retained_inputs": pair_path}).encode()
        endpoint = {"commit": "a", "files": {"source": {"blob": blob_path, "sha256": sha,
                                                        "length": len(raw_blob)}}}
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            transfer = root / "startup"
            (transfer / "blobs").mkdir(parents=True)
            (transfer / "context.json").write_bytes(context)
            with patch.dict(install.__globals__, host=root, transfer=transfer):
                for slot in ("example", "harness", "collection"):
                    target = root / ".chrono-harness/state" / slot / "full.json"
                    for commit, blob, declared_attempt, pair_ok, error in (
                        ("other", b"wrong", "1", False, "another native attempt"),
                        ("other", b"wrong", "2", False, "differs from its detector receipt"),
                        ("other", b"wrong", "2", True, "snapshot differs from submitted base"),
                        ("a", b"wrong", "2", True, "retained snapshot blob differs"),
                        ("a", raw_blob, "2", True, None),
                    ):
                        with self.subTest(slot=slot, error=error):
                            pair = json.dumps({"base": {**endpoint, "commit": commit},
                                               "candidate": {**endpoint, "commit": "b"}}).encode()
                            (transfer / "pair.json").write_bytes(pair)
                            (transfer / "blobs" / sha).write_bytes(blob)
                            binding = {"run": "4", "attempt": declared_attempt,
                                       "context": hashlib.sha256(context).hexdigest(),
                                       "pair": hashlib.sha256(pair).hexdigest() if pair_ok else "wrong"}
                            with patch.dict(os.environ, CHRONO_STARTUP_BINDING=json.dumps(binding),
                                            GITHUB_RUN_ID="4", GITHUB_RUN_ATTEMPT="2"):
                                if error:
                                    with self.assertRaisesRegex(ValueError, error):
                                        install(slot)
                                    self.assertFalse(target.exists())
                                else:
                                    install(slot)
                                    self.assertEqual(target.read_bytes(), context)
                                    self.assertEqual((root / pair_path).read_bytes(), pair)
                                    self.assertEqual((root / blob_path).read_bytes(), raw_blob)


if __name__ == "__main__":
    soft_limit, _ = resource.getrlimit(resource.RLIMIT_FSIZE)
    # Darwin and Linux represent infinity differently.
    file_size_limit = None if soft_limit == resource.RLIM_INFINITY else soft_limit
    print(json.dumps({"rlimit_fsize_bytes": file_size_limit}), flush=True)
    unittest.main()
