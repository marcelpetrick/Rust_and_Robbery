# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of third_party_licenses.py: notices of every linked crate."""

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path


def load(name):
    path = Path(__file__).resolve().parent.parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


licenses = load("third_party_licenses")
ROOT = Path(__file__).resolve().parents[2]


def package(tmp, name, license_expr, files, authors=("A. Author",)):
    """A package entry of cargo metadata, with its licence files on disk."""
    folder = Path(tmp) / f"{name}-1.0.0"
    folder.mkdir()
    for file_name, text in files.items():
        (folder / file_name).write_text(text, encoding="utf-8")
    return {
        "id": f"{name} 1.0.0",
        "name": name,
        "version": "1.0.0",
        "license": license_expr,
        "license_file": None,
        "authors": list(authors),
        "repository": f"https://example.invalid/{name}",
        "manifest_path": str(folder / "Cargo.toml"),
    }


def dep(pkg, kind=None):
    return {"pkg": pkg, "dep_kinds": [{"kind": kind, "target": None}]}


def metadata(tmp, bsd_files):
    packages = [
        package(tmp, "rr_game", "GPL-3.0-or-later", {}),
        package(tmp, "bsdcrate", "BSD-3-Clause", bsd_files),
        package(tmp, "mitcrate", "MIT OR Apache-2.0", {}, ("Zoë Ünal",)),
        package(tmp, "devonly", "MIT", {"LICENSE": "dev"}),
    ]
    nodes = [
        {
            "id": "rr_game 1.0.0",
            "deps": [dep("bsdcrate 1.0.0"), dep("devonly 1.0.0", "dev")],
        },
        {"id": "bsdcrate 1.0.0", "deps": [dep("mitcrate 1.0.0")]},
        {"id": "mitcrate 1.0.0", "deps": []},
        {"id": "devonly 1.0.0", "deps": []},
    ]
    return {
        "packages": packages,
        "workspace_members": ["rr_game 1.0.0"],
        "resolve": {"nodes": nodes},
    }


class Notices(unittest.TestCase):
    def test_bsd_copyright_line_and_fallback_text_are_written(self):
        with tempfile.TemporaryDirectory() as tmp:
            meta = metadata(
                tmp,
                {
                    "LICENSE": "Copyright (c) 2026, Ørjan Ångström\nAll rights reserved.\n"
                },
            )
            text = licenses.render(
                meta, "rr_game", "x86_64-unknown-linux-gnu", ROOT / "tools" / "licenses"
            )
        self.assertIn("Copyright (c) 2026, Ørjan Ångström", text)
        self.assertIn("## bsdcrate 1.0.0", text)
        self.assertIn("## mitcrate 1.0.0", text)
        self.assertIn("Zoë Ünal", text)
        self.assertIn("Permission is hereby granted, free of charge", text)
        self.assertIn("Apache License", text)
        self.assertNotIn("devonly", text)
        self.assertNotIn("## rr_game", text)

    def test_bsd_crate_without_licence_file_is_an_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            meta = metadata(tmp, {})
            with self.assertRaisesRegex(
                ValueError, "bsdcrate 1.0.0 ships no licence file"
            ):
                licenses.render(
                    meta,
                    "rr_game",
                    "x86_64-unknown-linux-gnu",
                    ROOT / "tools" / "licenses",
                )

    def test_a_repeated_text_is_printed_once(self):
        with tempfile.TemporaryDirectory() as tmp:
            meta = metadata(tmp, {"LICENSE-APACHE": "Apache License\nsame\n"})
            folder = Path(meta["packages"][2]["manifest_path"]).parent
            (folder / "LICENSE-APACHE").write_text(
                "Apache License\nsame\n", encoding="utf-8"
            )
            text = licenses.render(meta, "rr_game", "t", ROOT / "tools" / "licenses")
        self.assertEqual(text.count("Apache License\nsame"), 1)
        self.assertIn("Same text as LICENSE-APACHE of bsdcrate 1.0.0 above.", text)

    def test_fence_is_longer_than_any_backtick_run(self):
        self.assertEqual(licenses.fence("a ```` b"), "`````")
        self.assertEqual(licenses.fence("plain"), "```")

    def test_licence_ids(self):
        self.assertEqual(
            licenses.licence_ids(
                "(MIT OR Apache-2.0) AND Unicode-3.0 OR Apache-2.0 WITH LLVM-exception"
            ),
            {"MIT", "Apache-2.0", "Unicode-3.0"},
        )
        self.assertEqual(licenses.licence_ids("MIT/Apache-2.0"), {"MIT", "Apache-2.0"})

    def test_main_writes_the_file_from_saved_metadata(self):
        with tempfile.TemporaryDirectory() as tmp:
            meta = metadata(tmp, {"LICENSE-MIT": "Copyright 2026 B\n"})
            saved = Path(tmp) / "meta.json"
            saved.write_text(json.dumps(meta), encoding="utf-8")
            out = Path(tmp) / "out" / "THIRD-PARTY.md"
            code = licenses.main(
                ["--target", "t", "--metadata", str(saved), "--output", str(out)]
            )
            self.assertEqual(code, 0)
            self.assertIn("Copyright 2026 B", out.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
