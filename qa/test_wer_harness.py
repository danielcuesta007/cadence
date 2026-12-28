"""qa/wer-harness.sh must never score clips it could not hear, nor qa/wer-fixtures.sh keep silent ones."""

import json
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

    def run_harness(self, clips, headless, models=("model.bin",)):
        for clip in clips:
            (self.root / "qa/clips" / clip).write_bytes(b"")
        tool = self.root / "target/release/cadence-headless"
        tool.write_text("#!/bin/sh\n" + headless)
        tool.chmod(0o755)
        env = dict(os.environ, HOME=str(self.root / "home"), WER_NO_BUILD="1",
                   WER_MANIFEST=str(self.manifest), WER_OUT=str(self.out))
        return subprocess.run([str(self.root / "qa/wer-harness.sh"), *models],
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

    def test_a_clip_with_no_words_heard_counts_as_every_word_missed(self):
        result = self.run_harness(["a.wav", "b.wav"], 'case "$2" in *b.wav) '
            """echo '{"no_speech": true, "refined_transcript": null, "timings_ms": {"asr": 5}}'; exit 1;; esac\n"""
            + self.HEARS)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("WER 50.000% (2/4)", result.stdout)

    def test_a_recognition_error_is_not_silence(self):
        result = self.run_harness(["a.wav", "b.wav"],
            """echo '{"no_speech": false, "refined_transcript": null, "timings_ms": {"asr": 5}}'; exit 1\n""")
        self.assertEqual(result.returncode, 1)
        self.assertIn("a.wav: speech recognition failed", result.stderr)

    def test_a_broken_model_does_not_lose_the_others(self):
        result = self.run_harness(["a.wav", "b.wav"],
                                  'case "$5" in bad.bin) echo "bad model" >&2; exit 1;; esac\n' + self.HEARS,
                                  models=("bad.bin", "good.bin"))
        self.assertEqual(result.returncode, 1)
        self.assertIn("bad.bin: not scored", result.stderr)
        self.assertEqual(list(json.loads(self.out.read_text())["results"]), ["good.bin"])

    def test_an_empty_manifest_is_not_a_perfect_score(self):
        for text in ("", "a.wav\t\n"):
            self.manifest.write_text(text)
            result = self.run_harness(["a.wav"], self.HEARS)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(self.out.read_text(), "saved")


class WerFixturesTest(unittest.TestCase):
    def make_clips(self, size):
        """Runs the script with a stand-in `say` whose files are `size` bytes."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = pathlib.Path(tmp.name)
        (root / "qa/fixtures/wer").mkdir(parents=True)
        (root / "qa/fixtures/wer/manifest.tsv").write_text("the full list")
        (root / "bin").mkdir()
        shutil.copy(QA / "wer-fixtures.sh", root / "qa/wer-fixtures.sh")
        say = root / "bin/say"
        say.write_text(f'#!/bin/sh\nhead -c {size} /dev/zero > "$6"\n')
        say.chmod(0o755)
        env = dict(os.environ, PATH=f"{root / 'bin'}:{os.environ['PATH']}")
        result = subprocess.run([str(root / "qa/wer-fixtures.sh")], capture_output=True, text=True, env=env)
        return result, root / "qa/fixtures"

    def test_silent_recordings_are_refused_and_not_kept(self):
        result, fixtures = self.make_clips(4096)
        self.assertEqual(result.returncode, 1)
        self.assertIn("recorded no sound", result.stderr)
        self.assertEqual(list(fixtures.rglob("*.wav")), [])
        self.assertEqual((fixtures / "wer/manifest.tsv").read_text(), "the full list")

    def test_makes_every_clip_and_the_hello_recording(self):
        result, fixtures = self.make_clips(20000)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(list((fixtures / "wer").glob("*.wav"))), 15)
        self.assertTrue((fixtures / "hello.wav").exists())
        self.assertEqual((fixtures / "wer/manifest.tsv").read_text(),
                         (QA / "fixtures/wer/manifest.tsv").read_text())


if __name__ == "__main__":
    unittest.main()
