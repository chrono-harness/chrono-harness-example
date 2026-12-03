from pathlib import Path
from runpy import run_path

# Load the current source even when Python has cached this module.
root = Path(__file__).parent
greeting = run_path(str(root / "message.py"))["greeting"]
decisions = run_path(str(root / ".chrono-harness/ci/host_decisions.py"))
cases = decisions["BUSINESS_CASES"]

for text, expected in [(Path("message.txt").read_text(), "hello"), *cases]:
    actual = greeting(text)
    if actual != expected:
        raise SystemExit(f"greeting({text!r}): expected {expected!r}, got {actual!r}")

decisions["report_runtime_inputs"]()
