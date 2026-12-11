"""Apply the example and template adoption policies to Python observations."""
import json
import re
import sys
from functools import cache
from pathlib import Path


SOURCE = Path(__file__).with_name("installer_storage.rs")


@cache
def projection(name):
    start = f'macro_rules! {name} {{\n    () => {{ r#"'
    return SOURCE.read_text(encoding="utf-8").split(start, 1)[1].split('"#', 1)[0]


WHITESPACE, BUSINESS_CASES = projection("host_projection").splitlines()
TRIM_CHARS = "".join(chr(int(code, 16)) for code in WHITESPACE.split())
BUSINESS_CASES = json.loads(BUSINESS_CASES)


@cache
def rules(group):
    return dict(line.split(" ", 1) for line in projection(group + "_projection").splitlines())


def require(group, rule, observed, error, expected=None):
    """Apply the registered predicate to facts obtained by the adapter."""
    instruction = rules(group)[rule]
    if instruction == "equal":
        accepted = observed == expected
    elif instruction == "literal-false":
        accepted = observed is False
    elif instruction.startswith("pattern "):
        accepted = re.fullmatch(instruction.removeprefix("pattern "), observed)
    else:
        accepted = observed == json.loads(instruction)
    if rules("admission")["decision"][bool(accepted)] != "a":
        raise ValueError(error)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--adopted-executable"]:
        actual, expected, version, platform = sys.argv[2:]
        try:
            require("adoption", "executable", actual,
                    f"chrono-pr {version} for {platform} has {actual}, expected {expected}",
                    expected)
        except ValueError as error:
            raise SystemExit(str(error))
        raise SystemExit(0)

    raise SystemExit("expected --adopted-executable ACTUAL EXPECTED VERSION PLATFORM")
