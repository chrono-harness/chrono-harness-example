"""Apply the example and template adoption policies to Python observations."""
import json
import re
import sys
from functools import cache
from pathlib import Path


SOURCE = Path(__file__).with_name("installer_storage.rs")
sys.path.insert(0, str(SOURCE.parent / "host-policy" / sys.platform))
try:
    import host_policy as _native
finally:
    sys.path.pop(0)


@cache
def projection(name):
    return _native.projection(name, SOURCE)


WHITESPACE, TRIM_CHARS, BUSINESS_CASES = _native.host_values(projection("host_projection"))


@cache
def rules(group):
    return _native.rules(group, projection)


def require(group, rule, observed, error, expected=None):
    """Apply the registered predicate to facts obtained by the adapter."""
    return _native.require(rules, group, rule, observed, error, expected)










if __name__ == "__main__":
    if sys.argv[1:2] == ["--adopted-executable"]:
        actual, expected, version, platform = sys.argv[2:]
        try:
            _native.executable(require, actual, expected, version, platform)
        except ValueError as error:
            raise SystemExit(str(error))
        raise SystemExit(0)

    raise SystemExit("expected --adopted-executable ACTUAL EXPECTED VERSION PLATFORM")
