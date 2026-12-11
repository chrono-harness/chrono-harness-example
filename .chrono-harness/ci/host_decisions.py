"""Adapt Python, shell and GitHub observations to the verified host decisions."""
import json
import os
import re
import sys
from functools import cache
from pathlib import Path


SOURCE = Path(__file__).with_name("installer_storage.rs")


@cache
def projection(name):
    start = f'macro_rules! {name} {{\n    () => {{ r#"'
    return SOURCE.read_text(encoding="utf-8").split(start, 1)[1].split('"#', 1)[0]


WHITESPACE, STORAGE, RUST, LINKS, BUSINESS_CASES = projection("host_projection").splitlines()
TRIM_CHARS = "".join(chr(int(code, 16)) for code in WHITESPACE.split())
BUSINESS_CASES = json.loads(BUSINESS_CASES)


def storage():
    """Reject the first contained path, or return the selected data directory."""
    overrides = [os.environ.get(name) for name in
                 ("CHRONO_EXAMPLE_INSTALL_ROOT", "MISE_DATA_DIR", "XDG_DATA_HOME")]
    explicit, mise, xdg = overrides
    decision = int(STORAGE[4 * bool(explicit) + 2 * bool(mise) + bool(xdg)])
    if decision == 0:
        data = os.environ["HOME"] + "/.local/share/mise"
    elif decision == 1:
        data = xdg + "/mise"
    else:
        data = (mise, explicit)[decision - 2]
    installs = os.environ.get("MISE_INSTALLS_DIR") or data + "/installs"
    store = os.environ.get("MISE_INSTALL_STORE_DIR") or installs
    downloads = os.environ.get("MISE_DOWNLOADS_DIR") or data + "/downloads"
    checkout = Path.cwd()
    for location in (data, installs, store, downloads):
        destination = Path(location).resolve()
        if destination == checkout or checkout in destination.parents:
            print(f"Choose a mise storage directory outside the checkout: {destination}",
                  file=sys.stderr)
            raise SystemExit(2)
    return data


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

    # The suffix preserves a trailing newline in a directory passed through sh.
    data = storage()
    hosted = os.environ.get("GITHUB_ACTIONS") == "true"
    options = {(): False, ("--with-rust",): True, ("--with-rust=true",): True,
               ("--with-rust=false",): False}
    try:
        needs_rust = options[tuple(sys.argv[1:])]
    except KeyError:
        raise SystemExit("expected --with-rust or --with-rust=true|false")
    print(RUST[2 * hosted + needs_rust], LINKS)
    print(data, end=".")
