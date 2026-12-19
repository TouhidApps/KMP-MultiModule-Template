"""Tests for use_env.py: the local backend override (config/README.md).

Run: python3 -m unittest discover -s scripts -p "test_*.py"
"""

import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import use_env  # noqa: E402


class CheckUrlTest(unittest.TestCase):
    def test_https_with_a_slash_is_always_fine(self):
        use_env.check_url("BASE_URL", "https://abc.com/uat/", allow_local_http=False)

    def test_needs_the_trailing_slash(self):
        with self.assertRaises(SystemExit):
            use_env.check_url("BASE_URL", "https://abc.com", allow_local_http=True)

    def test_http_only_for_a_local_backend(self):
        for url in ("http://localhost:3000/", "http://127.0.0.1:3000/", "http://10.0.2.2:3000/"):
            use_env.check_url("BASE_URL", url, allow_local_http=True)
        for url in ("http://abc.com/", "http://192.168.1.5:3000/", "http://localhost.abc.com/"):
            with self.assertRaises(SystemExit, msg=url):
                use_env.check_url("BASE_URL", url, allow_local_http=True)

    def test_http_never_without_the_local_override(self):
        with self.assertRaises(SystemExit):
            use_env.check_url("BASE_URL", "http://localhost:3000/", allow_local_http=False)


class LocalOverrideTest(unittest.TestCase):
    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp())

    def write(self, text):
        (self.dir / "local.properties").write_text(text)

    def test_no_file_changes_nothing(self):
        self.assertEqual(use_env.local_overrides("uat", self.dir), {})

    def test_uat_takes_the_backend_addresses(self):
        self.write("BASE_URL=http://localhost:3000/\nWEB_URL=http://localhost:3000/\nAPP_NAME=Nope\n")
        self.assertEqual(
            use_env.local_overrides("uat", self.dir),
            {"BASE_URL": "http://localhost:3000/", "WEB_URL": "http://localhost:3000/"},
        )

    def test_prod_refuses_a_local_file(self):
        self.write("BASE_URL=http://localhost:3000/\n")
        with self.assertRaises(SystemExit):
            use_env.local_overrides("prod", self.dir)


class NetworkSecurityConfigTest(unittest.TestCase):
    def test_blocks_plain_http_by_default(self):
        xml = use_env.network_security_config([])
        self.assertIn('<base-config cleartextTrafficPermitted="false"', xml)
        self.assertNotIn("domain-config", xml)

    def test_allows_plain_http_only_to_the_local_backend(self):
        xml = use_env.network_security_config(["http://localhost:3000/", "https://abc.com/"])
        self.assertIn('<base-config cleartextTrafficPermitted="false"', xml)
        self.assertIn('<domain-config cleartextTrafficPermitted="true">', xml)
        self.assertIn('<domain includeSubdomains="false">localhost</domain>', xml)
        self.assertNotIn("abc.com", xml)


if __name__ == "__main__":
    unittest.main()
