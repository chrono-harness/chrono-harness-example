"""Run the host's Rust archive with this interpreter's standard library."""
import sys
from pathlib import Path

directory = Path(__file__).resolve().parent
native = directory.parent / "state/native" / sys.platform / "archive"
library = native / "archive_context_host.abi3.so"
if not library.is_file():
    raise SystemExit("Missing archive extension. Run sh .chrono-harness/ci/native.sh archive")
sys.path.insert(0, str(native))
import archive_context_host
if Path(archive_context_host.__file__).resolve() != library.resolve():
    raise ImportError("unexpected archive context location")

raise SystemExit(archive_context_host.run(__file__))
