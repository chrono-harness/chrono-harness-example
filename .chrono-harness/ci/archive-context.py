"""Run the host's Rust archive with this interpreter's standard library."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).with_name("archive-context") / "python" / sys.platform))
import archive_context_host

raise SystemExit(archive_context_host.run(__file__))
