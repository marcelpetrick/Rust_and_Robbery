# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of sbom_validate.py: the official validators pass a sound pair and
fail each kind of broken file. They need the pinned environment of
tools/sbom (made by scripts/release_assets.sh); without it they are skipped."""

import copy
import importlib.util
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
VALIDATOR = ROOT / "scripts" / "sbom_validate.py"
PYTHON = ROOT / "target" / "tools" / "sbom" / "bin" / "python"


def load(name):
    path = Path(__file__).resolve().parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


fixtures = load("test_sbom")


@unittest.skipUnless(PYTHON.exists(), "the environment of tools/sbom is not installed")
class Validators(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = fixtures.make_tree(self.tmp.name)
        self.cdx, self.spdx = fixtures.derive(self.root)

    def tearDown(self):
        self.tmp.cleanup()

    def validate(self, cdx=None, spdx=None):
        folder = Path(self.tmp.name)
        paths = (folder / "x-sbom.cdx.json", folder / "x-sbom.spdx.json")
        for path, data in zip(paths, (cdx or self.cdx, spdx or self.spdx)):
            path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
        return subprocess.run(
            [str(PYTHON), "-I", str(VALIDATOR), *map(str, paths)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=False,
        )

    def assertFails(self, result, message):
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn(message, result.stderr)

    def test_a_sound_pair_is_valid(self):
        result = self.validate()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("are valid", result.stdout)

    def test_a_schema_break_in_cyclonedx(self):
        cdx = copy.deepcopy(self.cdx)
        cdx["components"][0]["type"] = "bogus"
        self.assertFails(self.validate(cdx=cdx), "$.components[0].type")

    def test_an_unknown_licence_in_cyclonedx(self):
        cdx = copy.deepcopy(self.cdx)
        cdx["components"][1]["licenses"] = [{"expression": "MIT OR Foo-Bar-Licence"}]
        self.assertFails(self.validate(cdx=cdx), "Foo-Bar-Licence")

    def test_an_unknown_licence_in_spdx(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["packages"][1]["licenseDeclared"] = "Foo-Bar-Licence"
        self.assertFails(self.validate(spdx=spdx), "Foo-Bar-Licence")

    def test_a_package_without_download_location(self):
        spdx = copy.deepcopy(self.spdx)
        del spdx["packages"][1]["downloadLocation"]
        self.assertFails(self.validate(spdx=spdx), "SPDX parse")

    def test_a_dangling_relationship_end(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["relationships"].append(
            {
                "spdxElementId": "SPDXRef-DOCUMENT",
                "relationshipType": "DEPENDS_ON",
                "relatedSpdxElement": "SPDXRef-none",
            }
        )
        self.assertFails(self.validate(spdx=spdx), "SPDXRef-none")

    def test_wrong_arguments(self):
        result = subprocess.run(
            [str(PYTHON), "-I", str(VALIDATOR)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 2)


if __name__ == "__main__":
    unittest.main()
