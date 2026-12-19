"""Tests for rename_project.py (docs/guides/rename-project.md).

Run: python3 -m unittest discover -s scripts -p "test_*.py"
"""

import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import rename_project as rp  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parent.parent
NEW = rp.Names(package="com.example.shop", app_id="com.example.shop.app", name="Shop Now")


class ValidationTest(unittest.TestCase):
    def test_accepts_a_reverse_domain(self):
        self.assertEqual(rp.package_problem("com.example.shop"), None)

    def test_rejects_bad_packages(self):
        for bad in ["example", "Com.example", "com..example", "com.1example", "com.example.", "com.in.app", "bd.kmp"]:
            self.assertIsNotNone(rp.package_problem(bad), bad)

    def test_app_id_has_no_underscore_for_ios(self):
        self.assertIsNone(rp.app_id_problem("com.example.app"))
        self.assertIsNotNone(rp.app_id_problem("com.my_shop.app"))

    def test_name_must_be_safe_in_every_file_format(self):
        self.assertIsNone(rp.name_problem("Shop Now 2"))
        self.assertIsNone(rp.name_problem("দোকান"))
        for bad in ["", "A & B", 'Say "hi"', "a: b", "x#y", "<b>", "back\\slash", " padded"]:
            self.assertIsNotNone(rp.name_problem(bad), bad)


class ReplaceTest(unittest.TestCase):
    def test_kotlin_packages_follow_the_new_package(self):
        text = "package bd.kmp.app\nimport bd.kmp.core.ui.Theme\nimport bd.kmp.feature.flowers.FlowersEntry\n"
        self.assertEqual(
            rp.replace_text(text, NEW),
            "package com.example.shop.app\nimport com.example.shop.core.ui.Theme\n"
            "import com.example.shop.feature.flowers.FlowersEntry\n",
        )

    def test_app_id_is_used_where_an_id_is_meant(self):
        text = (
            "    namespace: bd.kmp.app\n    applicationId: bd.kmp.app\n"
            'PRODUCT_BUNDLE_IDENTIFIER = "bd.kmp.app";\n'
            "IOS_BUNDLE_ID=bd.kmp.app\nhttps://play.google.com/store/apps/details?id=bd.kmp.app\n"
            "mainClass: bd.kmp.app.MainKt\n"
        )
        self.assertEqual(
            rp.replace_text(text, rp.Names("com.example.shop", "com.example.shopper", "Shop Now")),
            "    namespace: com.example.shop.app\n    applicationId: com.example.shopper\n"
            'PRODUCT_BUNDLE_IDENTIFIER = "com.example.shopper";\n'
            "IOS_BUNDLE_ID=com.example.shopper\nhttps://play.google.com/store/apps/details?id=com.example.shopper\n"
            "mainClass: com.example.shop.app.MainKt\n",
        )

    def test_paths_and_the_name(self):
        text = 'ROOT / "core/common/src/bd/kmp/common/env"\nAPP_NAME=KMP.BD\nMAIL_FROM=KMP.BD Admin <a@b.c>\n'
        self.assertEqual(
            rp.replace_text(text, NEW),
            'ROOT / "core/common/src/com/example/shop/common/env"\nAPP_NAME=Shop Now\nMAIL_FROM=Shop Now Admin <a@b.c>\n',
        )

    def test_leaves_look_alikes_alone(self):
        text = "abd.kmp x\nbd.kmpx\nhttps://kmp.bd/about\nmybd/kmp\n"
        self.assertEqual(rp.replace_text(text, NEW), text)


class WholeTemplateTest(unittest.TestCase):
    """Renames an exported copy of this repository, as a new project would."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.root = pathlib.Path(cls.tmp.name) / "copy"
        cls.root.mkdir()
        # The working tree as git sees it (tracked and new files, not ignored ones).
        listed = subprocess.run(
            ["git", "-C", str(REPO), "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
            check=True, capture_output=True,
        ).stdout.decode()
        for name in filter(None, listed.split("\0")):
            source = REPO / name
            if source.is_file():
                target = cls.root / name
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source, target)
        subprocess.run(["git", "init", "-q", str(cls.root)], check=True)
        subprocess.run(["git", "-C", str(cls.root), "add", "-A"], check=True)
        cls.dry = rp.rename(cls.root, NEW, dry_run=True)
        cls.untouched = (cls.root / "config/uat/env.properties").read_text()
        cls.report = rp.rename(cls.root, NEW, dry_run=False)

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def read(self, path):
        return (self.root / path).read_text(encoding="utf-8")

    def test_dry_run_changes_nothing_and_counts_the_same(self):
        self.assertIn("KMP.BD", self.untouched)
        self.assertEqual(self.dry.moved_folders, self.report.moved_folders)
        self.assertEqual(self.dry.changed_files, self.report.changed_files)

    def test_no_template_value_is_left(self):
        self.assertEqual(self.report.leftovers, [])
        self.assertGreater(len(self.report.changed_files), 400)

    def test_source_folders_moved(self):
        self.assertGreaterEqual(len(self.report.moved_folders), 30)
        self.assertTrue((self.root / "core/common/src/com/example/shop/common").is_dir())
        self.assertEqual(list(self.root.glob("**/bd/kmp")), [])
        self.assertEqual([p for p in self.root.glob("**/src*/bd") if p.is_dir()], [])

    def test_ids_and_name(self):
        uat = self.read("config/uat/env.properties")
        self.assertIn("APP_NAME=Shop Now", uat)
        self.assertIn("ANDROID_APPLICATION_ID=com.example.shop.app", uat)
        self.assertIn("IOS_BUNDLE_ID=com.example.shop.app", uat)
        self.assertIn('PRODUCT_BUNDLE_IDENTIFIER = "com.example.shop.app";', self.read("app/iosApp/module.xcodeproj/project.pbxproj"))
        self.assertIn('DEFAULT_APP_NAME: &str = "Shop Now"', self.read("backend/rust-topcoat/crates/core/src/config.rs"))
        self.assertIn("com/example/shop/common/env", self.read("scripts/use_env.py"))

    def test_the_guide_and_this_script_keep_the_template_values(self):
        self.assertIn("bd.kmp", self.read("docs/guides/rename-project.md"))
        self.assertIn('"bd.kmp"', self.read("scripts/rename_project.py"))

    def test_running_it_again_finds_nothing_to_do(self):
        again = rp.rename(self.root, NEW, dry_run=True)
        self.assertEqual((again.moved_folders, again.changed_files), ([], []))


if __name__ == "__main__":
    unittest.main()
