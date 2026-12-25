# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of sbom.py: the CycloneDX file of a release completed, its SPDX twin
derived, and the check that both name the same parts."""

import copy
import hashlib
import importlib.util
import json
import re
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


def load(name):
    path = Path(__file__).resolve().parent.parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


sbom = load("sbom")
ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "sbom.py"
INDEX = "registry+https://github.com/rust-lang/crates.io-index#"
SHA_A = "a" * 64
SHA_B = "b" * 64


def font_bytes(names):
    """A minimal TrueType file whose name table holds the given (id, text)."""
    records = b""
    strings = b""
    for name_id, text in names:
        data = text.encode("utf-16-be")
        records += struct.pack(">6H", 3, 1, 0x409, name_id, len(data), len(strings))
        strings += data
    count = len(names)
    table = struct.pack(">3H", 0, count, 6 + 12 * count) + records + strings
    header = struct.pack(">I4H", 0x00010000, 1, 16, 0, 0)
    directory = struct.pack(">4sIII", b"name", 0, 12 + 16, len(table))
    return header + directory + table


OFL_TEXT = (
    "Copyright (c) 2010, Jörg Müller (mail@example.invalid)\r\n"
    "\r\n"
    "This Font Software is licensed under the SIL Open Font License, Version 1.1.\r\n"
    "\r\n"
    "Copyright Holder. This restriction only applies to the primary font name as\r\n"
)

FONT_SOURCES = """# Font sources

Both fonts come from Google Fonts (<https://github.com/google/fonts>).

| File | Font | License | License file | Source |
| --- | --- | --- | --- | --- |
| `Fell-Regular.ttf` | Fell | OFL-1.1 | `Fell-OFL.txt` | <https://example.invalid/fell.ttf> |
"""

TEXTURE_SOURCES = """# Texture sources

All textures in this folder come from ambientCG (<https://ambientcg.com>) and are licensed CC0 1.0.

| Name | ambientCG asset | Page | License |
| --- | --- | --- | --- |
| `oak` | WoodFloor043 | <https://ambientcg.com/view?id=WoodFloor043> | CC0 1.0 |
| `oak_dark` | Planks037A | <https://ambientcg.com/view?id=Planks037A> | CC0 1.0 |
"""


def make_tree(tmp):
    """A repository tree with one font and two texture sets."""
    root = Path(tmp) / "repo"
    fonts = root / sbom.FONT_DIR
    textures = root / sbom.TEXTURE_DIR
    fonts.mkdir(parents=True)
    textures.mkdir(parents=True)
    (fonts / "Fell-Regular.ttf").write_bytes(
        font_bytes([(5, "Version 3.00 "), (9, "Ígino Märini")])
    )
    (fonts / "Fell-OFL.txt").write_text(OFL_TEXT, encoding="utf-8", newline="")
    (fonts / "SOURCES.md").write_text(FONT_SOURCES, encoding="utf-8")
    (textures / "SOURCES.md").write_text(TEXTURE_SOURCES, encoding="utf-8")
    for name in ("oak", "oak_dark"):
        for kind in ("color", "normal", "rough"):
            (textures / f"{name}_{kind}.jpg").write_bytes(f"{name}{kind}".encode())
    return root


def cyclonedx(root):
    """A small CycloneDX 1.5 file shaped like the cargo-cyclonedx output."""
    game = f"path+file://{root}/crates/rr_game#0.8.0"
    core = f"path+file://{root}/crates/rr_core#0.8.0"
    return {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "serialNumber": "urn:uuid:0b8ab8f6-1f37-4c2c-9a52-5d1c1e1f8d10",
        "metadata": {
            "timestamp": "2026-12-25T09:05:47.810905769Z",
            "tools": [
                {"vendor": "CycloneDX", "name": "cargo-cyclonedx", "version": "0.5.10"}
            ],
            "component": {
                "type": "application",
                "bom-ref": game,
                "name": "rr_game",
                "version": "0.8.0",
                "licenses": [{"expression": "GPL-3.0-or-later"}],
                "purl": "pkg:cargo/rr_game@0.8.0?download_url=file://.",
                "components": [
                    {
                        "type": "library",
                        "bom-ref": f"{game} bin-target-0",
                        "name": "rr_game",
                        "version": "0.8.0",
                        "licenses": [{"expression": "GPL-3.0-or-later"}],
                        "purl": "pkg:cargo/rr_game@0.8.0?download_url=file://.#src/lib.rs",
                    },
                    {
                        "type": "application",
                        "bom-ref": f"{game} bin-target-1",
                        "name": "rust_and_robbery",
                        "version": "0.8.0",
                        "licenses": [{"expression": "GPL-3.0-or-later"}],
                        "purl": "pkg:cargo/rr_game@0.8.0?download_url=file://.#src/main.rs",
                    },
                ],
            },
        },
        "components": [
            {
                "type": "library",
                "bom-ref": core,
                "name": "rr_core",
                "version": "0.8.0",
                "licenses": [{"expression": "GPL-3.0-or-later"}],
                "purl": "pkg:cargo/rr_core@0.8.0?download_url=file://../rr_core",
            },
            {
                "type": "library",
                "bom-ref": INDEX + "serde@1.0.230",
                "author": "Erick Tryzelaar <erick@example.invalid>, David Tolnay (dt)",
                "name": "serde",
                "version": "1.0.230",
                "description": "A serialization framework",
                "hashes": [{"alg": "SHA-256", "content": SHA_A}],
                "licenses": [{"expression": "MIT  OR  Apache-2.0"}],
                "purl": "pkg:cargo/serde@1.0.230",
                "externalReferences": [
                    {"type": "website", "url": "https://serde.rs"},
                    {"type": "vcs", "url": "https://github.com/serde-rs/serde"},
                ],
            },
            {
                "type": "library",
                "bom-ref": INDEX + "zune-jpeg@0.5.19",
                "name": "zune-jpeg",
                "version": "0.5.19",
                "hashes": [{"alg": "SHA-256", "content": SHA_B}],
                "licenses": [{"expression": "MIT OR Apache-2.0"}],
                "purl": "pkg:cargo/zune-jpeg@0.5.19",
            },
        ],
        "dependencies": [
            {"ref": game, "dependsOn": [core, INDEX + "zune-jpeg@0.5.19"]},
            {"ref": core, "dependsOn": [INDEX + "serde@1.0.230"]},
            {"ref": INDEX + "serde@1.0.230", "dependsOn": []},
            {"ref": INDEX + "zune-jpeg@0.5.19", "dependsOn": []},
        ],
    }


def metadata():
    """cargo metadata of the fixture: the game links rr_core, serde and
    zune-jpeg; cc is only a build dependency."""
    normal = [{"kind": None, "target": None}]
    packages = [
        ("rr_game", "0.8.0"),
        ("rr_core", "0.8.0"),
        ("serde", "1.0.230"),
        ("zune-jpeg", "0.5.19"),
        ("cc", "1.15.0"),
    ]
    edges = {
        "rr_game 0.8.0": [
            ("rr_core 0.8.0", normal),
            ("zune-jpeg 0.5.19", normal),
            ("cc 1.15.0", [{"kind": "build", "target": None}]),
        ],
        "rr_core 0.8.0": [("serde 1.0.230", normal)],
    }
    return {
        "packages": [
            {"id": f"{name} {version}", "name": name, "version": version}
            for name, version in packages
        ],
        "workspace_members": ["rr_game 0.8.0", "rr_core 0.8.0"],
        "resolve": {
            "nodes": [
                {
                    "id": f"{name} {version}",
                    "deps": [
                        {"pkg": pkg, "dep_kinds": kinds}
                        for pkg, kinds in edges.get(f"{name} {version}", [])
                    ],
                }
                for name, version in packages
            ]
        },
    }


LINKED = {("serde", "1.0.230"), ("zune-jpeg", "0.5.19")}
NAMESPACE = "https://example.invalid/releases/v0.8.1"


def derive(root):
    complete = sbom.complete(cyclonedx(root), root)
    spdx = sbom.to_spdx(complete, "rust_and_robbery-v0.8.1-x", NAMESPACE)
    return complete, spdx


class Licences(unittest.TestCase):
    def test_spaces_are_normalised(self):
        self.assertEqual(
            sbom.normalise_licence(" Apache-2.0  OR  MIT "), "Apache-2.0 OR MIT"
        )
        self.assertEqual(sbom.normalise_licence("GPL-3.0-or-later"), "GPL-3.0-or-later")

    def test_an_empty_licence_is_refused(self):
        for text in ("", "  ", None):
            with self.subTest(text=text), self.assertRaisesRegex(
                ValueError, "no licence"
            ):
                sbom.normalise_licence(text)

    def test_a_record_spelling_maps_or_fails(self):
        self.assertEqual(sbom.record_licence("CC0 1.0"), "CC0-1.0")
        self.assertEqual(sbom.record_licence("OFL-1.1"), "OFL-1.1")
        with self.assertRaises(ValueError):
            sbom.record_licence("public domain")


class Assets(unittest.TestCase):
    def test_fonts_are_read_from_the_files_and_their_record(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            fonts = sbom.font_parts(root)
            data = (root / sbom.FONT_DIR / "Fell-Regular.ttf").read_bytes()
        self.assertEqual(len(fonts), 1)
        font = fonts[0]
        self.assertEqual(font["bom-ref"], f"file:{sbom.FONT_DIR}/Fell-Regular.ttf")
        self.assertEqual(font["type"], "file")
        self.assertEqual(font["name"], "Fell-Regular.ttf")
        self.assertEqual(font["version"], "3.00")
        self.assertEqual(font["author"], "Ígino Märini")
        self.assertEqual(
            font["copyright"], "Copyright (c) 2010, Jörg Müller (mail@example.invalid)"
        )
        self.assertEqual(font["licenses"], [{"expression": "OFL-1.1"}])
        self.assertEqual(
            font["hashes"],
            [{"alg": "SHA-256", "content": hashlib.sha256(data).hexdigest()}],
        )
        self.assertEqual(
            font["supplier"],
            {"name": "Google Fonts", "url": ["https://github.com/google/fonts"]},
        )
        self.assertIn(
            {"type": "distribution", "url": "https://example.invalid/fell.ttf"},
            font["externalReferences"],
        )

    def test_a_font_whose_licence_text_disagrees_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            (root / sbom.FONT_DIR / "Fell-OFL.txt").write_text(
                "Apache License 2.0", encoding="utf-8"
            )
            with self.assertRaisesRegex(ValueError, "Fell-OFL.txt"):
                sbom.font_parts(root)

    def test_a_font_without_a_record_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            (root / sbom.FONT_DIR / "Other.ttf").write_bytes(font_bytes([]))
            with self.assertRaisesRegex(ValueError, "Other.ttf"):
                sbom.font_parts(root)

    def test_textures_map_to_their_exact_set(self):
        with tempfile.TemporaryDirectory() as tmp:
            textures = sbom.texture_parts(make_tree(tmp))
        self.assertEqual(len(textures), 6)
        by_name = {part["name"]: part for part in textures}
        dark = by_name["oak_dark_rough.jpg"]
        self.assertIn(
            {"type": "website", "url": "https://ambientcg.com/view?id=Planks037A"},
            dark["externalReferences"],
        )
        self.assertNotIn("distribution", json.dumps(dark))
        self.assertEqual(dark["licenses"], [{"expression": "CC0-1.0"}])
        self.assertEqual(
            dark["supplier"], {"name": "ambientCG", "url": ["https://ambientcg.com"]}
        )
        self.assertEqual(
            dark["hashes"][0]["content"],
            hashlib.sha256(b"oak_darkrough").hexdigest(),
        )
        self.assertIn("Planks037A", dark["description"])
        self.assertIn("WoodFloor043", by_name["oak_color.jpg"]["description"])

    def test_a_texture_without_a_row_or_a_row_without_files_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            (root / sbom.TEXTURE_DIR / "elm_color.jpg").write_bytes(b"x")
            with self.assertRaisesRegex(ValueError, "elm_color.jpg"):
                sbom.texture_parts(root)
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            for kind in ("color", "normal", "rough"):
                (root / sbom.TEXTURE_DIR / f"oak_{kind}.jpg").unlink()
            with self.assertRaisesRegex(ValueError, "oak"):
                sbom.texture_parts(root)

    def test_a_texture_with_an_unknown_map_kind_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            (root / sbom.TEXTURE_DIR / "oak_height.jpg").write_bytes(b"x")
            with self.assertRaisesRegex(ValueError, "oak_height.jpg"):
                sbom.texture_parts(root)

    def test_the_real_records_cover_every_shipped_file(self):
        fonts = sbom.font_parts(ROOT)
        textures = sbom.texture_parts(ROOT)
        self.assertEqual(
            sorted(part["name"] for part in fonts),
            sorted(p.name for p in (ROOT / sbom.FONT_DIR).glob("*.ttf")),
        )
        self.assertEqual(
            len(textures), len(list((ROOT / sbom.TEXTURE_DIR).glob("*.jpg")))
        )
        for part in fonts:
            self.assertEqual(part["licenses"], [{"expression": "OFL-1.1"}])
            self.assertTrue(
                any(r["type"] == "distribution" for r in part["externalReferences"])
            )

    def test_the_provenance_table_agrees_with_the_font_record_and_files(self):
        # docs/provenance.md keeps its own font table; it must not drift.
        text = (ROOT / "docs" / "provenance.md").read_text(encoding="utf-8")
        record = (ROOT / sbom.FONT_DIR / "SOURCES.md").read_text(encoding="utf-8")
        rows = {row["File"]: row for row in sbom.table_rows(record, "File", "x")}
        for part in sbom.font_parts(ROOT):
            with self.subTest(font=part["name"]):
                line = next(line for line in text.splitlines() if part["name"] in line)
                cells = [sbom.unwrap(cell) for cell in line.strip("|").split("|")]
                licence_file = f"{sbom.FONT_DIR}/{rows[part['name']]['License file']}"
                self.assertIn(part["hashes"][0]["content"], cells)
                self.assertIn(rows[part["name"]]["License"], cells)
                self.assertIn(licence_file, cells)


class Complete(unittest.TestCase):
    def test_no_build_path_is_left_and_refs_stay_consistent(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            complete = sbom.complete(cyclonedx(root), root)
            self.assertEqual(sbom.check_cyclonedx(complete, root), [])
        text = json.dumps(complete)
        self.assertNotIn(str(root), text)
        self.assertNotIn("file://", text)
        self.assertEqual(
            complete["metadata"]["component"]["bom-ref"],
            "path+file:crates/rr_game#0.8.0",
        )
        self.assertNotIn("purl", complete["metadata"]["component"])

    def test_this_script_is_listed_as_a_tool(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            complete = sbom.complete(cyclonedx(root), root)
            spdx = sbom.to_spdx(complete, "x", NAMESPACE)
        names = [tool["name"] for tool in complete["metadata"]["tools"]]
        self.assertEqual(names, ["cargo-cyclonedx", "rust_and_robbery-sbom.py"])
        self.assertEqual(
            spdx["creationInfo"]["creators"],
            ["Tool: cargo-cyclonedx-0.5.10", "Tool: rust_and_robbery-sbom.py"],
        )

    def test_assets_join_the_parts_and_the_graph(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            complete = sbom.complete(cyclonedx(root), root)
        files = [c for c in complete["components"] if c["type"] == "file"]
        self.assertEqual(len(files), 7)
        game = next(
            d
            for d in complete["dependencies"]
            if d["ref"] == "path+file:crates/rr_game#0.8.0"
        )
        for part in files:
            self.assertIn(part["bom-ref"], game["dependsOn"])

    def test_licences_are_normalised_in_the_cyclonedx_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            complete = sbom.complete(cyclonedx(root), root)
        serde = next(c for c in complete["components"] if c["name"] == "serde")
        self.assertEqual(serde["licenses"], [{"expression": "MIT OR Apache-2.0"}])

    def test_a_component_with_two_licence_entries_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            doc = cyclonedx(root)
            doc["components"][1]["licenses"].append({"license": {"id": "MIT"}})
            with self.assertRaisesRegex(
                ValueError, "^serde@1.0.230: not one licence expression$"
            ):
                sbom.complete(doc, root)

    def test_a_licence_that_is_not_an_expression_is_refused(self):
        # cargo-cyclonedx 0.5.10 writes only expressions.
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            doc = cyclonedx(root)
            doc["components"][2]["licenses"] = [{"license": {"id": "Zlib"}}]
            with self.assertRaisesRegex(
                ValueError, "^zune-jpeg@0.5.19: not one licence expression$"
            ):
                sbom.complete(doc, root)


class Spdx(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = make_tree(self.tmp.name)
        self.cdx, self.spdx = derive(self.root)

    def tearDown(self):
        self.tmp.cleanup()

    def package(self, name):
        return next(p for p in self.spdx["packages"] if p["name"] == name)

    def test_the_document_head(self):
        doc = self.spdx
        self.assertEqual(doc["spdxVersion"], "SPDX-2.3")
        self.assertEqual(doc["dataLicense"], "CC0-1.0")
        self.assertEqual(doc["SPDXID"], "SPDXRef-DOCUMENT")
        self.assertEqual(doc["name"], "rust_and_robbery-v0.8.1-x")
        self.assertEqual(
            doc["documentNamespace"],
            NAMESPACE
            + "/rust_and_robbery-v0.8.1-x-0b8ab8f6-1f37-4c2c-9a52-5d1c1e1f8d10",
        )
        self.assertEqual(doc["creationInfo"]["created"], "2026-12-25T09:05:47Z")
        self.assertIn("Tool: cargo-cyclonedx-0.5.10", doc["creationInfo"]["creators"])

    def test_a_crate_maps_every_field(self):
        serde = self.package("serde")
        self.assertEqual(serde["versionInfo"], "1.0.230")
        self.assertEqual(
            serde["downloadLocation"],
            "https://crates.io/api/v1/crates/serde/1.0.230/download",
        )
        self.assertEqual(
            serde["checksums"], [{"algorithm": "SHA256", "checksumValue": SHA_A}]
        )
        self.assertEqual(serde["licenseDeclared"], "MIT OR Apache-2.0")
        self.assertEqual(serde["licenseConcluded"], "NOASSERTION")
        self.assertEqual(serde["copyrightText"], "NOASSERTION")
        self.assertEqual(serde["supplier"], "NOASSERTION")
        self.assertFalse(serde["filesAnalyzed"])
        self.assertEqual(serde["primaryPackagePurpose"], "LIBRARY")
        self.assertEqual(serde["homepage"], "https://serde.rs")
        self.assertEqual(
            serde["externalRefs"],
            [
                {
                    "referenceCategory": "PACKAGE-MANAGER",
                    "referenceType": "purl",
                    "referenceLocator": "pkg:cargo/serde@1.0.230",
                }
            ],
        )
        self.assertIn("Erick Tryzelaar", serde["comment"])

    def test_unknown_data_reads_noassertion(self):
        core = self.package("rr_core")
        self.assertEqual(core["downloadLocation"], "NOASSERTION")
        self.assertNotIn("checksums", core)
        self.assertNotIn("externalRefs", core)
        texture = self.package("oak_color.jpg")
        self.assertEqual(texture["downloadLocation"], "NOASSERTION")
        self.assertEqual(texture["supplier"], "Organization: ambientCG")
        self.assertEqual(
            texture["homepage"], "https://ambientcg.com/view?id=WoodFloor043"
        )
        self.assertEqual(texture["primaryPackagePurpose"], "FILE")

    def test_a_font_carries_its_source_and_copyright(self):
        font = self.package("Fell-Regular.ttf")
        self.assertEqual(font["downloadLocation"], "https://example.invalid/fell.ttf")
        self.assertEqual(font["licenseDeclared"], "OFL-1.1")
        self.assertIn("Jörg Müller", font["copyrightText"])
        self.assertEqual(font["supplier"], "Organization: Google Fonts")

    def test_ids_are_unique_and_valid(self):
        ids = [p["SPDXID"] for p in self.spdx["packages"]]
        self.assertEqual(len(ids), len(set(ids)))
        for spdx_id in ids:
            self.assertRegex(spdx_id, r"^SPDXRef-[A-Za-z0-9.-]+$")

    def test_relationships_cover_the_whole_graph(self):
        ids = {p["name"]: p["SPDXID"] for p in self.spdx["packages"]}
        game = next(
            p["SPDXID"]
            for p in self.spdx["packages"]
            if p["name"] == "rr_game" and p["primaryPackagePurpose"] == "APPLICATION"
        )
        relations = {
            (r["spdxElementId"], r["relationshipType"], r["relatedSpdxElement"])
            for r in self.spdx["relationships"]
        }
        self.assertIn(("SPDXRef-DOCUMENT", "DESCRIBES", game), relations)
        self.assertIn((game, "CONTAINS", ids["rust_and_robbery"]), relations)
        self.assertIn((game, "DEPENDS_ON", ids["rr_core"]), relations)
        self.assertIn((ids["rr_core"], "DEPENDS_ON", ids["serde"]), relations)
        self.assertIn((game, "DEPENDS_ON", ids["Fell-Regular.ttf"]), relations)
        self.assertEqual(len(self.spdx["packages"]), 6 + 7)

    def test_the_check_passes_on_a_derived_pair(self):
        self.assertEqual(sbom.check(self.cdx, self.spdx, self.root, LINKED), [])

    def test_utf8_is_written_as_text(self):
        out = Path(self.tmp.name) / "x.spdx.json"
        sbom.write_json(out, self.spdx)
        self.assertIn("Jörg Müller", out.read_text(encoding="utf-8"))


class Check(unittest.TestCase):
    """Each broken or incomplete file is caught."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = make_tree(self.tmp.name)
        self.cdx, self.spdx = derive(self.root)

    def tearDown(self):
        self.tmp.cleanup()

    def errors(self, cdx=None, spdx=None):
        return "\n".join(self.error_list(cdx, spdx))

    def error_list(self, cdx=None, spdx=None, linked=LINKED):
        return sbom.check(cdx or self.cdx, spdx or self.spdx, self.root, linked)

    def test_the_linked_crates_come_from_cargo_metadata(self):
        self.assertEqual(sbom.linked_crates(metadata(), "rr_game"), LINKED)

    def test_a_linked_crate_missing_from_both_files(self):
        cdx, spdx = copy.deepcopy(self.cdx), copy.deepcopy(self.spdx)
        ref = INDEX + "serde@1.0.230"
        cdx["components"] = [c for c in cdx["components"] if c["bom-ref"] != ref]
        cdx["dependencies"] = [d for d in cdx["dependencies"] if d["ref"] != ref]
        for entry in cdx["dependencies"]:
            entry["dependsOn"] = [r for r in entry["dependsOn"] if r != ref]
        gone = next(p["SPDXID"] for p in spdx["packages"] if p["name"] == "serde")
        spdx["packages"] = [p for p in spdx["packages"] if p["SPDXID"] != gone]
        spdx["relationships"] = [
            r for r in spdx["relationships"] if gone not in r.values()
        ]
        self.assertEqual(
            self.error_list(cdx, spdx),
            ["CycloneDX: the program links serde 1.0.230, which is not listed"],
        )

    def test_a_listed_crate_the_program_does_not_link(self):
        self.assertEqual(
            self.error_list(linked={("serde", "1.0.230")}),
            ["CycloneDX: zune-jpeg 0.5.19 is listed, but the program does not link it"],
        )

    def test_the_document_describes_another_package(self):
        serde = next(p["SPDXID"] for p in self.spdx["packages"] if p["name"] == "serde")
        moved = copy.deepcopy(self.spdx)
        moved["relationships"][0]["relatedSpdxElement"] = serde
        second = copy.deepcopy(self.spdx)
        second["relationships"].append(
            {
                "spdxElementId": "SPDXRef-DOCUMENT",
                "relationshipType": "DESCRIBES",
                "relatedSpdxElement": serde,
            }
        )
        for spdx in (moved, second):
            with self.subTest(describes=len(spdx["relationships"])):
                self.assertEqual(
                    self.error_list(spdx=spdx),
                    [
                        "SPDX: the document must DESCRIBE the program rr_game 0.8.0 alone"
                    ],
                )

    def test_a_stale_asset_in_both_files(self):
        # The pair agrees, but the texture on disk is not the one listed.
        cdx, spdx = copy.deepcopy(self.cdx), copy.deepcopy(self.spdx)
        part = next(c for c in cdx["components"] if c["name"] == "oak_color.jpg")
        part["hashes"] = [{"alg": "SHA-256", "content": SHA_B}]
        package = next(p for p in spdx["packages"] if p["name"] == "oak_color.jpg")
        package["checksums"] = [{"algorithm": "SHA256", "checksumValue": SHA_B}]
        self.assertEqual(
            self.error_list(cdx, spdx),
            ["CycloneDX: oak_color.jpg differs from the file or its record"],
        )

    def test_an_asset_the_program_does_not_depend_on(self):
        # Both files drop the edge from the game to one texture.
        cdx, spdx = copy.deepcopy(self.cdx), copy.deepcopy(self.spdx)
        ref = f"file:{sbom.TEXTURE_DIR}/oak_color.jpg"
        game = cdx["metadata"]["component"]["bom-ref"]
        entry = next(d for d in cdx["dependencies"] if d["ref"] == game)
        entry["dependsOn"].remove(ref)
        ids = {p["name"]: p["SPDXID"] for p in spdx["packages"]}
        spdx["relationships"] = [
            r
            for r in spdx["relationships"]
            if not (
                r["relationshipType"] == "DEPENDS_ON"
                and r["relatedSpdxElement"] == ids["oak_color.jpg"]
            )
        ]
        self.assertEqual(
            self.error_list(cdx, spdx),
            ["CycloneDX: the program does not depend on oak_color.jpg"],
        )

    def test_a_part_missing_in_spdx(self):
        spdx = copy.deepcopy(self.spdx)
        gone = next(p for p in spdx["packages"] if p["name"] == "serde")
        spdx["packages"].remove(gone)
        self.assertIn(
            "part only in the CycloneDX file: serde 1.0.230", self.error_list(spdx=spdx)
        )

    def test_a_part_that_differs(self):
        spdx = copy.deepcopy(self.spdx)
        next(p for p in spdx["packages"] if p["name"] == "serde")["versionInfo"] = "9"
        errors = self.error_list(spdx=spdx)
        self.assertIn("part only in the CycloneDX file: serde 1.0.230", errors)
        self.assertIn("part only in the SPDX file: serde 9", errors)

    def test_a_part_whose_kind_differs(self):
        spdx = copy.deepcopy(self.spdx)
        package = next(p for p in spdx["packages"] if p["name"] == "rust_and_robbery")
        package["primaryPackagePurpose"] = "LIBRARY"
        self.assertIn(
            "part only in the SPDX file: rust_and_robbery 0.8.0",
            self.error_list(spdx=spdx),
        )

    def test_a_dependency_on_a_part_that_does_not_exist(self):
        # A dangling SPDX relationship end is a test of sbom_validate.py.
        cdx = copy.deepcopy(self.cdx)
        cdx["dependencies"][0]["dependsOn"].append("nowhere")
        self.assertEqual(
            self.error_list(cdx=cdx),
            ["CycloneDX: dependency on 'nowhere', which is not a part"],
        )

    def test_a_lost_dependency_edge(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["relationships"] = [
            r for r in spdx["relationships"] if r["relationshipType"] != "DEPENDS_ON"
        ]
        self.assertIn(
            "DEPENDS_ON missing in the SPDX file: rr_core 0.8.0 -> serde 1.0.230",
            self.error_list(spdx=spdx),
        )

    def test_a_missing_or_badly_spaced_licence(self):
        # Whether an expression is valid is a test of sbom_validate.py.
        cdx = copy.deepcopy(self.cdx)
        del cdx["components"][1]["licenses"]
        self.assertIn(
            "CycloneDX: serde@1.0.230: no single licence", self.error_list(cdx=cdx)
        )
        cdx = copy.deepcopy(self.cdx)
        cdx["components"][1]["licenses"] = [{"expression": "MIT  OR Apache-2.0"}]
        self.assertIn(
            "CycloneDX: serde@1.0.230: licence 'MIT  OR Apache-2.0' is not written "
            "as 'MIT OR Apache-2.0'",
            self.error_list(cdx=cdx),
        )
        spdx = copy.deepcopy(self.spdx)
        next(p for p in spdx["packages"] if p["name"] == "serde")[
            "licenseDeclared"
        ] = "MIT  OR Apache-2.0"
        self.assertIn(
            "part only in the SPDX file: serde 1.0.230", self.error_list(spdx=spdx)
        )

    def test_a_missing_asset_or_hash(self):
        cdx = copy.deepcopy(self.cdx)
        cdx["components"] = [
            c for c in cdx["components"] if c["name"] != "oak_color.jpg"
        ]
        self.assertIn(
            "CycloneDX: the bundled file oak_color.jpg is missing",
            self.error_list(cdx=cdx),
        )
        cdx = copy.deepcopy(self.cdx)
        del next(c for c in cdx["components"] if c["name"] == "serde")["hashes"]
        self.assertIn("CycloneDX: serde@1.0.230: no SHA-256", self.error_list(cdx=cdx))

    def test_a_build_path_left_in_a_file(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["packages"][0]["comment"] = f"built in {self.root}"
        self.assertIn(
            f"SPDX: build path {self.root} in the file", self.error_list(spdx=spdx)
        )
        cdx = copy.deepcopy(self.cdx)
        cdx["components"][1]["description"] = "from file:///x"
        self.assertIn(
            "CycloneDX: build path 'file://' in the file", self.error_list(cdx=cdx)
        )

    def test_a_package_whose_files_were_analysed(self):
        # spdx-tools accepts filesAnalyzed true without files; the twin of a
        # CycloneDX part never has them.
        spdx = copy.deepcopy(self.spdx)
        next(p for p in spdx["packages"] if p["name"] == "serde")[
            "filesAnalyzed"
        ] = True
        self.assertEqual(
            self.error_list(spdx=spdx),
            ["SPDX: serde 1.0.230: filesAnalyzed must be false"],
        )

    def test_a_file_without_the_program_stops_the_check(self):
        cdx = copy.deepcopy(self.cdx)
        del cdx["metadata"]["component"]
        self.assertEqual(
            self.error_list(cdx=cdx)[-1], "CycloneDX: no metadata.component"
        )

    def test_a_wrong_cyclonedx_head(self):
        # The SPDX head is a test of sbom_validate.py.
        cdx = copy.deepcopy(self.cdx)
        cdx["specVersion"] = "1.4"
        self.assertIn(
            "CycloneDX: bomFormat must be CycloneDX and specVersion 1.5",
            self.error_list(cdx=cdx),
        )


def include_targets(sources):
    """The files the include_bytes! lines of the Rust sources name, and the
    lines that cannot be read. A concat! with one $name is expanded with every
    "value" of a call of its macro_rules! in the same file."""
    found, unread = set(), []
    for source in sources:
        text = source.read_text(encoding="utf-8")
        for match in re.finditer(r"include_bytes!\(", text):
            depth, end = 1, match.end()
            while depth:
                depth += {"(": 1, ")": -1}.get(text[end], 0)
                end += 1
            argument = " ".join(text[match.end() : end - 1].split())
            literal = re.fullmatch(r'"([^"]+)"', argument)
            joined = re.fullmatch(
                r'concat!\(((?:"[^"]*"|\$\w+)(?:, (?:"[^"]*"|\$\w+))*)\)', argument
            )
            paths = []
            if literal:
                paths = [literal[1]]
            elif joined:
                pieces = joined[1].split(", ")
                macro = re.findall(r"macro_rules! (\w+)", text[: match.start()])
                values = (
                    re.findall(rf'\b{macro[-1]}!\("([^"]+)"\)', text) if macro else []
                )
                if sum(piece.startswith("$") for piece in pieces) == 1:
                    paths = [
                        "".join(
                            v if p.startswith("$") else p.strip('"') for p in pieces
                        )
                        for v in values
                    ]
            if not paths:
                line = text.count("\n", 0, match.start()) + 1
                unread.append(f"{source.name}:{line}: {argument}")
            for path in paths:
                found.add((source.parent / path).resolve())
    return found, unread


class BuiltInFiles(unittest.TestCase):
    """Every file the code builds in with include_bytes! is a bundled part."""

    def test_every_include_bytes_target_is_a_bundled_part(self):
        found, unread = include_targets(sorted(ROOT.glob("crates/*/src/**/*.rs")))
        self.assertEqual(unread, [])
        listed = {
            (ROOT / part["bom-ref"][len("file:") :]).resolve()
            for part in sbom.bundled_parts(ROOT)
        }
        self.assertEqual(
            sorted(p.relative_to(ROOT).as_posix() for p in found),
            sorted(p.relative_to(ROOT).as_posix() for p in listed),
        )

    def test_literal_and_macro_forms_are_read_and_others_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "src" / "a.rs"
            source.parent.mkdir()
            source.write_text(
                'const F: &[u8] = include_bytes!("../x/f.ttf");\n'
                "macro_rules! files {\n"
                '    ($name:literal) => { include_bytes!(concat!("../t/", $name, ".jpg")) };\n'
                "}\n"
                'const A: &[u8] = files!("a");\n'
                'const B: &[u8] = files!("b");\n'
                'const C: &[u8] = include_bytes!(env!("OUT"));\n',
                encoding="utf-8",
            )
            found, unread = include_targets([source])
            root = Path(tmp).resolve()
        self.assertEqual(
            sorted(p.relative_to(root).as_posix() for p in found),
            ["t/a.jpg", "t/b.jpg", "x/f.ttf"],
        )
        self.assertEqual(unread, ['a.rs:7: env!("OUT")'])


class CommandLine(unittest.TestCase):
    def run_script(self, *args):
        return subprocess.run(
            [sys.executable, "-I", str(SCRIPT), *map(str, args)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=False,
        )

    def test_complete_spdx_and_check_in_a_row(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            raw = Path(tmp) / "raw.cdx.json"
            cdx = Path(tmp) / "x-sbom.cdx.json"
            spdx = Path(tmp) / "x-sbom.spdx.json"
            raw.write_text(json.dumps(cyclonedx(root)), encoding="utf-8")
            meta = Path(tmp) / "metadata.json"
            meta.write_text(json.dumps(metadata()), encoding="utf-8")
            steps = (
                ("complete", "--root", root, raw, cdx),
                ("spdx", "--namespace-base", NAMESPACE, cdx, spdx),
                ("check", "--root", root, "--metadata", meta, cdx, spdx),
            )
            results = [self.run_script(*step) for step in steps]
            for result in results:
                self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(json.loads(spdx.read_text(encoding="utf-8"))["name"], "x")
            self.assertIn("13 parts", results[2].stdout)
            broken = json.loads(spdx.read_text(encoding="utf-8"))
            broken["packages"].pop()
            spdx.write_text(json.dumps(broken), encoding="utf-8")
            failed = self.run_script(
                "check", "--root", root, "--metadata", meta, cdx, spdx
            )
        self.assertEqual(failed.returncode, 1)
        self.assertIn("sbom check:", failed.stderr)

    def test_a_bad_record_stops_complete_with_a_message(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            (root / sbom.TEXTURE_DIR / "elm_color.jpg").write_bytes(b"x")
            raw = Path(tmp) / "raw.cdx.json"
            raw.write_text(json.dumps(cyclonedx(root)), encoding="utf-8")
            result = self.run_script("complete", "--root", root, raw, Path(tmp) / "o")
        self.assertEqual(result.returncode, 1)
        self.assertIn("elm_color.jpg", result.stderr)


if __name__ == "__main__":
    unittest.main()
