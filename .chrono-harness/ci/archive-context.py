"""Run the host's Rust archive with this interpreter's standard library."""
import sys
from pathlib import Path

directory = Path(__file__).resolve().parent
native = directory.parent / "state/native" / sys.platform / "archive"
library = native if native.is_dir() else directory / "archive-context/python" / sys.platform
sys.path.insert(0, str(library))
import archive_context_host
if Path(archive_context_host.__file__).resolve().parent != library.resolve():
    raise ImportError("unexpected archive context location")

raise SystemExit(archive_context_host.run(__file__))
