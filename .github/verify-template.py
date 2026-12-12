"""Render the example's selected release and exercise its adopted files."""
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

import yaml
from copier import run_copy


sys.path.insert(0, str(Path(__file__).resolve().parents[1] / ".chrono-harness/ci"))
from host_decisions import require


def require_adoption(rule, observed, error, expected=None):
    require("adoption", rule, observed, error, expected)


RELEASE_VERIFIER = re.compile(
    rb"(?m)^(        uses: chrono-harness/chrono-harness-host-release@)([a-f0-9]{40})$"
)


sys.path.insert(0, str(Path(__file__).with_name("template-verifier") / sys.platform))
try:
    import template_verifier as _native
finally:
    sys.path.pop(0)


def normalize_release_verifier(workflow):
    return _native.normalize(RELEASE_VERIFIER, workflow)


def verify(rendered):
    return _native.verify(rendered, globals())


def install_diagnostics(rendered):
    return _native.install_diagnostics(rendered, globals())


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as destination:
        verify(Path(destination))
        install_diagnostics(Path(destination))
