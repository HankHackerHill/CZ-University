"""Black-box checks for the public preview boundary on a temporary course tree."""

import hashlib
import os
import tempfile
import unittest
import zipfile
from pathlib import Path

from _gate_helpers import copy_into, run_gate, stage_script, write_text


V2 = "docs/curriculum/v2"
EXPECTED = {
    "ASSESSMENTS/GRADING_RUBRICS.md",
    "SAFETY_AUTHORIZATION.md",
    "STUDENT_GUIDE.md",
    "TEMPLATES/WEEKLY_SCORECARD.md",
    "WEEKS/W01/EVIDENCE_CHECKLIST.md",
    "WEEKS/W01/LABS/FRIDAY_PRACTICAL.md",
}


class LearnerPreview(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.course = self.root / V2
        self.script = stage_script(self.root, "package_learner_preview.py")
        copy_into(self.root, [f"{V2}/{path}" for path in EXPECTED])
        self.output = self.root / "preview.zip"

    def run_pack(self, *args):
        return run_gate(self.script, *args, cwd=self.root)

    def assert_refused(self):
        result = self.run_pack("--output", self.output)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertFalse(self.output.exists())

    def test_deterministic_members_and_receipt(self):
        for path in ("ASSESSMENTS/INSTRUCTOR/MIDPOINT_KEY.md", "ASSESSMENTS/ANSWER_KEY.md",
                     "WEEKS/W01/LABS/fixtures/friday/live.txt", "WEEKS/W01/ANSWER_KEYS/LABS_KEY.md",
                     "TEMPLATES/NEW_TEMPLATE.md", "curriculum.keys.v2.json"):
            write_text(self.course / path, "synthetic instructor-only sentinel")
        checked = self.run_pack()
        self.assertEqual(checked.returncode, 0, checked.stderr)
        for output in (self.output, self.root / "repeat.zip"):
            packed = self.run_pack("--output", output)
            self.assertEqual(packed.returncode, 0, packed.stderr)
            self.assertEqual(checked.stdout, packed.stdout)
            self.assertIn(hashlib.sha256(output.read_bytes()).hexdigest(), packed.stdout)
        self.assertEqual(self.output.read_bytes(), (self.root / "repeat.zip").read_bytes())
        with zipfile.ZipFile(self.output) as archive:
            self.assertEqual(archive.namelist(), sorted(EXPECTED))
            self.assertIn(b"PROPOSED", archive.comment)
            for name in EXPECTED:
                self.assertEqual(archive.read(name), (self.course / name).read_bytes())

    def test_substituted_instructor_content(self):
        write_text(self.course / "STUDENT_GUIDE.md", "synthetic answer copied under a public name")
        self.assert_refused()

    def test_missing_file(self):
        (self.course / "STUDENT_GUIDE.md").unlink()
        self.assert_refused()

    def test_symlink_even_to_identical_bytes(self):
        source = self.course / "STUDENT_GUIDE.md"
        other = self.root / "outside.md"
        source.rename(other)
        source.symlink_to(other)
        self.assert_refused()

    def test_ancestor_symlink(self):
        weeks = self.course / "WEEKS"
        other = self.root / "other-weeks"
        weeks.rename(other)
        weeks.symlink_to(other, target_is_directory=True)
        self.assert_refused()

    def test_special_file(self):
        source = self.course / "STUDENT_GUIDE.md"
        source.unlink()
        os.mkfifo(source)
        self.assert_refused()

    def test_existing_destination_untouched(self):
        self.output.write_bytes(b"previous file")
        result = self.run_pack("--output", self.output)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(self.output.read_bytes(), b"previous file")
        self.assertEqual(sorted(p.name for p in self.root.iterdir()), ["docs", "preview.zip", "scripts"])
