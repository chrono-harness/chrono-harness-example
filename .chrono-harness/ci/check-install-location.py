"""Exercise the installer without downloading any tools."""
import sys
import unittest
from pathlib import Path

from host_decisions import projection, require

DIRECTORY = Path(__file__).resolve().parent
INSTALLER = DIRECTORY / "install.sh"
sys.path.insert(0, str(DIRECTORY / "install-check" / sys.platform))
try:
    import install_check
finally:
    sys.path.pop(0)


class InstallLocation(unittest.TestCase):
    def test_storage_stays_outside_checkout(self):
        install_check.storage(self, INSTALLER, __file__)

    def test_missing_manager_selects_hosted_platform(self):
        install_check.missing_manager(INSTALLER, __file__)

    def test_rust_scope_and_links(self):
        install_check.rust_scope(INSTALLER, __file__)


class Adoption(unittest.TestCase):
    def test_policy_observations(self):
        install_check.adoption(self, projection, require)


if __name__ == "__main__":
    unittest.main()
