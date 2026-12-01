"""Exercise the validator CLI with redirected Windows and UTF-8 output."""

import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest


VALIDATOR = Path(__file__).with_name("validate_assets.py")


class ValidatorEncodingTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        (self.root / "scripts").mkdir()
        shutil.copyfile(VALIDATOR, self.root / "scripts" / VALIDATOR.name)
        (self.root / "src").mkdir()
        # Include a non-ASCII path so failure diagnostics test more than static text.
        self.extra_asset = self.root / "assets" / "тест.png"
        groups = runpy.run_path(str(VALIDATOR))["RUNTIME_GROUPS"]
        for name in [path for group in groups.values() for path in group] + ["assets/тест.png"]:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"fixture")
        (self.root / "src" / "main.rs").write_text(
            'const IMAGE: &[u8] = include_bytes!("../assets/тест.png");', encoding="utf-8"
        )
        subprocess.run(["git", "init", "--quiet", str(self.root)], check=True)
        subprocess.run(["git", "-C", str(self.root), "add", "."], check=True)

    def run_validator(self, encoding):
        env = os.environ.copy()
        env.update(PYTHONIOENCODING=encoding, PYTHONUTF8="0")
        return subprocess.run(
            [sys.executable, str(self.root / "scripts" / VALIDATOR.name)],
            cwd=self.root, env=env, capture_output=True, check=False,
        )

    def test_success_output_is_utf8(self):
        for encoding in ("cp1252", "utf-8"):
            with self.subTest(encoding=encoding):
                result = self.run_validator(encoding)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("Проверено обязательных ресурсов: 8.", result.stdout.decode("utf-8"))
                self.assertEqual(result.stderr, b"")

    def test_missing_asset_error_is_utf8_and_still_fails(self):
        self.extra_asset.unlink()
        for encoding in ("cp1252", "utf-8"):
            with self.subTest(encoding=encoding):
                result = self.run_validator(encoding)
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stdout, b"")
                error = result.stderr.decode("utf-8")
                self.assertIn("Отсутствуют обязательные ресурсы в Git или на диске:", error)
                self.assertIn("assets/тест.png", error)
                self.assertNotIn("UnicodeEncodeError", error)


if __name__ == "__main__":
    unittest.main()
