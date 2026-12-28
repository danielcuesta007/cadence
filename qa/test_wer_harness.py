"""qa/wer-harness.sh must never score clips it could not hear."""

import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

QA = pathlib.Path(__file__).resolve().parent


class WerHarnessTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        for folder in ("qa/clips", "target/release", "home/.cargo"):
            (self.root / folder).mkdir(parents=True)
        for name in ("wer-harness.sh", "wer.py"):
            shutil.copy(QA / name, self.root / "qa" / name)
        (self.root / "home/.cargo/env").write_text("")
        self.manifest = self.root / "qa/clips/manifest.tsv"
        self.manifest.write_text("a.wav\thello there\nb.wav\tgood night\n")
        self.out = self.root / "results.json"
        self.out.write_text("saved")

    def run_harness(self, clips, headless):
        for clip in clips:
            (self.root / "qa/clips" / clip).write_bytes(b"")
        tool = self.root / "target/release/cadence-headless"
        tool.write_text("#!/bin/sh\n" + headless)
        tool.chmod(0o755)
        env = dict(os.environ, HOME=str(self.root / "home"), WER_NO_BUILD="1",
                   WER_MANIFEST=str(self.manifest), WER_OUT=str(self.out))
        return subprocess.run([str(self.root / "qa/wer-harness.sh"), "model.bin"],
                              capture_output=True, text=True, env=env)

    HEARS = """echo '{"refined_transcript": "hello there", "timings_ms": {"asr": 5}}'\n"""

    def test_missing_clips_stop_it_and_keep_the_saved_results(self):
        result = self.run_harness(["a.wav"], self.HEARS)
        self.assertEqual(result.returncode, 1)
        self.assertIn("b.wav — run qa/wer-fixtures.sh", result.stderr)
        self.assertEqual(self.out.read_text(), "saved")

    def test_a_clip_that_fails_is_not_a_perfect_score(self):
        result = self.run_harness(["a.wav", "b.wav"],
                                  'case "$2" in *b.wav) echo "no GPU" >&2; exit 1;; esac\n' + self.HEARS)
        self.assertEqual(result.returncode, 1)
        self.assertIn("1 of 2 clips failed", result.stderr)
        self.assertIn("b.wav: no GPU", result.stderr)
        self.assertNotIn("WER", result.stdout)
        self.assertEqual(self.out.read_text(), "saved")

    def test_scores_clips_it_heard(self):
        result = self.run_harness(["a.wav", "b.wav"], self.HEARS)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("WER 50.000% (2/4)", result.stdout)
        self.assertIn('"wer": 0.5', self.out.read_text())


if __name__ == "__main__":
    unittest.main()
