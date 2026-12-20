"""Exercise the installer without downloading any tools."""
import sys
import unittest
from pathlib import Path

from host_decisions import NATIVE, projection, require

DIRECTORY = Path(__file__).resolve().parent
INSTALLER = DIRECTORY / "install.sh"
LIBRARY = NATIVE / "checks" if (NATIVE / "checks").is_dir() else DIRECTORY / "install-check" / sys.platform
sys.path.insert(0, str(LIBRARY))
try:
    import install_check
    if Path(install_check.__file__).resolve().parent != LIBRARY.resolve():
        raise ImportError("unexpected install check location")
    ENTRY = install_check.__file__ if LIBRARY == NATIVE / "checks" else __file__
finally:
    sys.path.pop(0)


class InstallLocation(unittest.TestCase):
    def test_storage_stays_outside_checkout(self):
        install_check.storage(self, INSTALLER, ENTRY)

    def test_missing_manager_selects_hosted_platform(self):
        install_check.missing_manager(INSTALLER, ENTRY)

    def test_rust_scope_and_links(self):
        install_check.rust_scope(INSTALLER, ENTRY)


class Adoption(unittest.TestCase):
    def test_policy_observations(self):
        install_check.adoption(self, projection, require)


if __name__ == "__main__":
    unittest.main()
