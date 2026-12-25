import importlib.util
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("vexel_icons", ROOT / "tools/vexel_icons.py")
icons = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(icons)


class IconToolTests(unittest.TestCase):
    def make_pack(self, root, pack_id, codepoint):
        directory = root / pack_id
        directory.mkdir()
        (directory / "font.ttf").write_bytes(pack_id.encode())
        (directory / "pack.json").write_text(json.dumps({
            "pack": {"id": pack_id, "family": f"Example {pack_id}", "font": "font.ttf"},
            "icons": {"folder": {"codepoint": codepoint}},
        }), encoding="utf-8")
        return directory

    def test_demo_catalog_matches_source(self):
        import tomllib

        directory = ROOT / "examples/icon_pack"
        pack, entries = icons.read_pack(tomllib.loads((directory / "icons.toml").read_text()))
        self.assertEqual((directory / "catalog.rs").read_text(), icons.rust_catalog(pack, entries))

    def test_rejects_duplicate_and_non_private_codepoints(self):
        for codepoint, error in [("U+E100", "duplicate"), ("U+0041", "private-use")]:
            with self.subTest(codepoint=codepoint), self.assertRaisesRegex(ValueError, error):
                icons.read_pack({
                    "pack": {"id": "example", "family": "Example"},
                    "icons": {
                        "first": {"codepoint": "U+E100"},
                        "second": {"codepoint": codepoint},
                    },
                })

    def test_run_rejects_conflicts_in_multiple_packs(self):
        with tempfile.TemporaryDirectory() as temporary, patch.object(icons, "verify_font"):
            root = Path(temporary)
            first = self.make_pack(root, "first", "U+E100")
            second = self.make_pack(root, "second", "U+E100")
            with self.assertRaisesRegex(ValueError, "U\\+E100 is used by both first and second"):
                icons.run_app([first, second], ["demo"])

    def test_run_builds_manifest_in_a_temporary_directory(self):
        with tempfile.TemporaryDirectory() as temporary, patch.object(icons, "verify_font"):
            root = Path(temporary)
            (root / "source.ttf").write_bytes(b"test font")
            manifest = root / "icons.toml"
            manifest.write_text(
                '[pack]\nid = "example"\nfamily = "Example Icons"\nfont = "source.ttf"\n'
                '[icons.folder]\ncodepoint = "U+E100"\n',
                encoding="utf-8",
            )

            def launch(packs, command):
                self.assertEqual(command, ["demo", "--flag"])
                self.assertEqual((packs[0] / "font.ttf").read_bytes(), b"test font")
                self.assertTrue((packs[0] / "pack.json").is_file())
                return 9

            with patch.object(icons, "run_app", side_effect=launch) as runner:
                result = icons.main(["run", "--manifest", str(manifest), "--", "demo", "--flag"])
                self.assertEqual(result, 9)
                self.assertFalse(runner.call_args.args[0][0].exists())

    def test_runs_kitty_with_both_fonts_and_matching_glyph_width(self):
        with tempfile.TemporaryDirectory() as temporary, patch.object(icons, "verify_font"):
            root = Path(temporary)
            first = self.make_pack(root, "first", "U+E100")
            second = self.make_pack(root, "second", "U+E101")

            def match_font(command, *, env, text):
                config = Path(env["FONTCONFIG_FILE"])
                pack_id = command[-1].split()[-1]
                return str(config.parent / "fonts" / f"{pack_id}.ttf")

            def run_kitty(command, *, env):
                self.assertEqual(command[0], "kitty")
                self.assertIn("symbol_map=U+E100 Example first", command)
                self.assertIn("symbol_map=U+E101 Example second", command)
                self.assertIn("narrow_symbols=U+E100 1", command)
                self.assertIn("narrow_symbols=U+E101 1", command)
                self.assertEqual(command[-3:], ["env", "VEXEL_ICON_PACKS=first,second", "demo"])
                config = Path(env["FONTCONFIG_FILE"])
                self.assertTrue(config.is_file())
                self.assertNotEqual(os.environ.get("FONTCONFIG_FILE"), str(config))
                return subprocess.CompletedProcess(command, 0)

            with patch.object(icons.subprocess, "check_output", side_effect=match_font):
                with patch.object(icons.subprocess, "run", side_effect=run_kitty) as kitty:
                    self.assertEqual(icons.run_app([first, second], ["demo"]), 0)
            kitty.assert_called_once()


if __name__ == "__main__":
    unittest.main()
