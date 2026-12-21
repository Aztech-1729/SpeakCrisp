"""Offline tests for benchmark metrics and provenance."""
import json
from pathlib import Path
import tempfile
import unittest

from benchmark_metrics import align, word_errors, reviewed_aliases, words
from model_benchmark import load_mucs, rescore, settings_for, verify_resume


class MetricsTests(unittest.TestCase):
    def test_normalization(self):
        self.assertEqual(words("किताब, १२! Don't"), ["किताब", "12", "dont"])

    def test_script_aliases_are_explicit_and_scoped(self):
        reference = "भाई code को fix करो"
        hypothesis = "भाई कोड को फिक्स करो"
        self.assertEqual(word_errors(reference, hypothesis), (2, 5))
        result = align(reference, hypothesis, {"code": ["कोड"], "fix": ["फिक्स"]})
        self.assertEqual(result["errors"], 0)
        self.assertEqual(result["alias_reference_words"], 2)
        self.assertEqual(result["by_script"]["latin"]["words"], 2)

    def test_no_phonetic_forgiveness(self):
        self.assertEqual(word_errors("code", "cold"), (1, 1))
        for bad in ({"code": ["cold"]}, {"code": ["दो शब्द"]}, {"wrong": ["गलत"]}):
            with self.assertRaises(ValueError):
                reviewed_aliases("code", bad)
        with self.assertRaises(ValueError):
            reviewed_aliases("code कोड", {"code": ["कोड"]})

    def test_edit_accounting(self):
        result = align("one two three", "one extra two")
        self.assertEqual(result["errors"], 2)
        self.assertEqual(result["substitutions"] + result["insertions"] + result["deletions"], 2)
        self.assertEqual(align("नमस्ते world", "")["deletions"], 2)
        self.assertEqual(align("", "extra")["insertions"], 1)

    def test_provenance_rejects_legacy_and_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "flex-0-batch.jsonl"
            output.write_text("{}\n")
            with self.assertRaises(ValueError):
                verify_resume(output, {"schema": 2})
            output.unlink()
            verify_resume(output, {"schema": 2})
            verify_resume(output, {"schema": 2})
            with self.assertRaises(ValueError):
                verify_resume(output, {"schema": 3})

    def test_mixed_selection_round_robin(self):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory)
            rows = [{"id": identifier, "reference_text": "यह code बहुत अच्छा है और सब ठीक है", "audio_path": identifier + ".wav"}
                    for identifier in ("a_1", "a_2", "b_1")]
            (work / "mucs.jsonl").write_text("\n".join(json.dumps(row) for row in rows))
            self.assertEqual(list(load_mucs(work, 3)), ["a_1", "b_1", "a_2"])
            with self.assertRaises(ValueError):
                load_mucs(work, 4)

    def test_settings(self):
        self.assertFalse(settings_for("flex", "mixed")["filler_word_removal_enabled"])
        self.assertEqual(settings_for("flexhi", "mixed")["selected_language"], "hi")
        self.assertEqual(settings_for("flexen", "mixed")["selected_language"], "en")
        self.assertIsNotNone(settings_for("triple", "mixed")["bilingual_models"]["mixed"])

    def test_rescore_separates_strict_and_reviewed(self):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory)
            (work / "clips.json").write_text(json.dumps({"clip": {
                "reference": "यह code", "language": "mixed", "condition": "clean"}}))
            row = {"clip": "clip", "text": "यह कोड", "bound_backend": "Vulkan0"}
            (work / "flex-0-batch.jsonl").write_text(json.dumps(row) + "\n")
            aliases = work / "aliases.json"
            aliases.write_text(json.dumps({"clip": {"code": ["कोड"]}}))
            group = rescore(work, aliases)["flex"][0]
            self.assertEqual(group["strict"]["wer"], 0.5)
            self.assertEqual(group["alias_aware"]["wer"], 0)
            self.assertEqual(group["nonempty"], 1)


if __name__ == "__main__":
    unittest.main()
