# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of sbom_validate.py: the official validators pass a sound pair and
fail each kind of broken file. They need the pinned environment of
tools/sbom, which the tools stage of localPipeline.sh installs. Without it
they are skipped, but under CI (CI set) they fail instead."""

import copy
import importlib.util
import json
import os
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


def need_validators(python=PYTHON, environ=os.environ):
    """Skips where the environment of tools/sbom is missing, fails under CI."""
    if python.exists():
        return
    if environ.get("CI"):
        raise AssertionError(f"{python} is missing: run ./localPipeline.sh tools")
    raise unittest.SkipTest("the environment of tools/sbom is not installed")


class MissingValidators(unittest.TestCase):
    def test_an_installed_environment_runs_the_tests(self):
        self.assertIsNone(need_validators(Path(__file__), {"CI": "true"}))

    def test_a_missing_environment_fails_under_ci(self):
        with self.assertRaisesRegex(AssertionError, "localPipeline.sh tools"):
            need_validators(Path("/nonexistent/python"), {"CI": "true"})

    def test_a_missing_environment_is_skipped_elsewhere(self):
        for environ in ({}, {"CI": ""}):
            with self.subTest(environ=environ), self.assertRaises(unittest.SkipTest):
                need_validators(Path("/nonexistent/python"), environ)


class Validators(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        need_validators()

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

    def test_a_broken_licence_expression_in_cyclonedx(self):
        # license-expression 30.4.4 raises on some of these instead of
        # reporting them; each still gets its line.
        cdx = copy.deepcopy(self.cdx)
        broken = ("MIT OR", "M!T", "MIT/Apache-2.0", "(MIT")
        for part, text in zip(cdx["components"][3:7], broken):
            part["licenses"] = [{"expression": text}]
        result = self.validate(cdx=cdx)
        for part in cdx["components"][3:7]:
            with self.subTest(part=part["name"]):
                self.assertFails(result, f"CycloneDX licence of {part['name']}: ")
        self.assertNotIn("Traceback", result.stderr)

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

    def test_broken_spdx_rules(self):
        # sbom.py check leaves the SPDX format rules to spdx-tools.
        spdx = copy.deepcopy(self.spdx)
        spdx["dataLicense"] = "MIT"
        spdx["documentNamespace"] = "no-uri"
        spdx["packages"][1]["SPDXID"] = spdx["packages"][0]["SPDXID"]
        spdx["packages"][2]["SPDXID"] = "SPDXRef-a_b"
        spdx["packages"][4]["checksums"][0]["checksumValue"] = "xyz"
        result = self.validate(spdx=spdx)
        for message in (
            'data_license must be "CC0-1.0"',
            "document_namespace must be a valid URI",
            "every spdx_id must be unique",
            "but is: SPDXRef-a_b",
            "64 lowercase hexadecimal digits",
        ):
            with self.subTest(message=message):
                self.assertFails(result, message)

    def test_a_wrong_spdx_version_or_time(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["spdxVersion"] = "SPDX-2.2"
        self.assertFails(self.validate(spdx=spdx), "SPDX version SPDX-2.2")
        spdx = copy.deepcopy(self.spdx)
        spdx["creationInfo"]["created"] = "2026-12-25T09:05:47.81Z"
        self.assertFails(self.validate(spdx=spdx), "does not match format")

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
