# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of sbom.py: the CycloneDX file of a release completed, its SPDX twin
derived, and the check that both name the same parts."""

import copy
import hashlib
import importlib.util
import json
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
                "licenses": [{"expression": "MIT  or  Apache-2.0"}],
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
                "licenses": [{"expression": "MIT/Apache-2.0"}],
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


NAMESPACE = "https://example.invalid/releases/v0.8.1"


def derive(root):
    complete = sbom.complete(cyclonedx(root), root)
    spdx = sbom.to_spdx(complete, "rust_and_robbery-v0.8.1-x", NAMESPACE)
    return complete, spdx


class Licences(unittest.TestCase):
    def test_spaces_and_operators_are_normalised(self):
        self.assertEqual(
            sbom.normalise_licence("MIT  or  Apache-2.0"), "MIT OR Apache-2.0"
        )
        self.assertEqual(
            sbom.normalise_licence(" Zlib and ( MIT OR Apache-2.0 ) "),
            "Zlib AND (MIT OR Apache-2.0)",
        )

    def test_a_cargo_slash_list_means_or(self):
        self.assertEqual(sbom.normalise_licence("MIT/Apache-2.0"), "MIT OR Apache-2.0")
        self.assertEqual(
            sbom.normalise_licence("Zlib AND MIT/Apache-2.0"),
            "Zlib AND (MIT OR Apache-2.0)",
        )

    def test_exceptions_plus_and_references_are_kept(self):
        for text in (
            "Apache-2.0 WITH LLVM-exception OR MIT",
            "GPL-2.0+",
            "LicenseRef-Proprietary-1",
            "(MIT OR Apache-2.0) AND Unicode-3.0",
        ):
            with self.subTest(text=text):
                self.assertEqual(sbom.normalise_licence(text), text)

    def test_broken_expressions_are_refused(self):
        for text in ("", "MIT OR", "(MIT", "MIT)", "MIT Apache-2.0", "AND MIT", "M!T"):
            with self.subTest(text=text), self.assertRaises(ValueError):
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

    def test_the_tool_object_form_of_cyclonedx_1_5_is_kept(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            raw = cyclonedx(root)
            raw["metadata"]["tools"] = {
                "components": [
                    {
                        "type": "application",
                        "name": "cargo-cyclonedx",
                        "version": "0.5.10",
                    }
                ]
            }
            complete = sbom.complete(raw, root)
            spdx = sbom.to_spdx(complete, "x", NAMESPACE)
        self.assertEqual(
            complete["metadata"]["tools"]["components"][1],
            {"type": "application", "name": "rust_and_robbery-sbom.py"},
        )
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
            with self.assertRaisesRegex(ValueError, "serde"):
                sbom.complete(doc, root)

    def test_a_licence_id_or_name_becomes_an_expression(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = make_tree(tmp)
            doc = cyclonedx(root)
            doc["components"][1]["licenses"] = [{"license": {"id": "MIT"}}]
            doc["components"][2]["licenses"] = [{"license": {"name": "Zlib"}}]
            complete = sbom.complete(doc, root)
        by_name = {c["name"]: c for c in complete["components"]}
        self.assertEqual(by_name["serde"]["licenses"], [{"expression": "MIT"}])
        self.assertEqual(by_name["zune-jpeg"]["licenses"], [{"expression": "Zlib"}])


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
        self.assertEqual(sbom.check(self.cdx, self.spdx, self.root), [])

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
        return "\n".join(sbom.check(cdx or self.cdx, spdx or self.spdx, self.root))

    def test_a_part_missing_in_spdx(self):
        spdx = copy.deepcopy(self.spdx)
        gone = next(p for p in spdx["packages"] if p["name"] == "serde")
        spdx["packages"].remove(gone)
        self.assertIn("serde", self.errors(spdx=spdx))

    def test_a_part_that_differs(self):
        spdx = copy.deepcopy(self.spdx)
        next(p for p in spdx["packages"] if p["name"] == "serde")["versionInfo"] = "9"
        self.assertIn("serde", self.errors(spdx=spdx))

    def test_a_part_whose_kind_differs(self):
        spdx = copy.deepcopy(self.spdx)
        package = next(p for p in spdx["packages"] if p["name"] == "rust_and_robbery")
        package["primaryPackagePurpose"] = "LIBRARY"
        self.assertIn("rust_and_robbery", self.errors(spdx=spdx))

    def test_a_dangling_relationship_end(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["relationships"].append(
            {
                "spdxElementId": "SPDXRef-DOCUMENT",
                "relationshipType": "DESCRIBES",
                "relatedSpdxElement": "SPDXRef-nothing",
            }
        )
        self.assertIn("SPDXRef-nothing", self.errors(spdx=spdx))
        cdx = copy.deepcopy(self.cdx)
        cdx["dependencies"][0]["dependsOn"].append("nowhere")
        self.assertIn("nowhere", self.errors(cdx=cdx))

    def test_a_lost_dependency_edge(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["relationships"] = [
            r for r in spdx["relationships"] if r["relationshipType"] != "DEPENDS_ON"
        ]
        self.assertIn("DEPENDS_ON", self.errors(spdx=spdx))

    def test_an_invalid_or_missing_licence(self):
        cdx = copy.deepcopy(self.cdx)
        cdx["components"][1]["licenses"] = [{"expression": "MIT OR"}]
        self.assertIn("serde", self.errors(cdx=cdx))
        cdx = copy.deepcopy(self.cdx)
        del cdx["components"][1]["licenses"]
        self.assertIn("serde", self.errors(cdx=cdx))
        spdx = copy.deepcopy(self.spdx)
        next(p for p in spdx["packages"] if p["name"] == "serde")[
            "licenseDeclared"
        ] = "MIT  OR Apache-2.0"
        self.assertIn("serde", self.errors(spdx=spdx))

    def test_duplicate_or_invalid_ids(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["packages"][1]["SPDXID"] = spdx["packages"][0]["SPDXID"]
        self.assertIn("SPDXID", self.errors(spdx=spdx))
        spdx = copy.deepcopy(self.spdx)
        spdx["packages"][0]["SPDXID"] = "SPDXRef-a_b"
        self.assertIn("SPDXRef-a_b", self.errors(spdx=spdx))

    def test_a_missing_asset_or_hash(self):
        cdx = copy.deepcopy(self.cdx)
        cdx["components"] = [
            c for c in cdx["components"] if c["name"] != "oak_color.jpg"
        ]
        self.assertIn("oak_color.jpg", self.errors(cdx=cdx))
        cdx = copy.deepcopy(self.cdx)
        del next(c for c in cdx["components"] if c["name"] == "serde")["hashes"]
        self.assertIn("serde", self.errors(cdx=cdx))

    def test_a_build_path_left_in_a_file(self):
        spdx = copy.deepcopy(self.spdx)
        spdx["packages"][0]["comment"] = f"built in {self.root}"
        self.assertIn("build path", self.errors(spdx=spdx))

    def test_a_broken_document_head(self):
        for key, value in (
            ("spdxVersion", "SPDX-2.2"),
            ("documentNamespace", "no-uri"),
            ("dataLicense", "MIT"),
        ):
            with self.subTest(key=key):
                spdx = copy.deepcopy(self.spdx)
                spdx[key] = value
                self.assertIn(key, self.errors(spdx=spdx))
        spdx = copy.deepcopy(self.spdx)
        spdx["creationInfo"]["created"] = "2026-12-25T09:05:47.81Z"
        self.assertIn("created", self.errors(spdx=spdx))
        cdx = copy.deepcopy(self.cdx)
        cdx["specVersion"] = "1.4"
        self.assertIn("specVersion", self.errors(cdx=cdx))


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
            steps = (
                ("complete", "--root", root, raw, cdx),
                ("spdx", "--namespace-base", NAMESPACE, cdx, spdx),
                ("check", "--root", root, cdx, spdx),
            )
            results = [self.run_script(*step) for step in steps]
            for result in results:
                self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(json.loads(spdx.read_text(encoding="utf-8"))["name"], "x")
            self.assertIn("13 parts", results[2].stdout)
            broken = json.loads(spdx.read_text(encoding="utf-8"))
            broken["packages"].pop()
            spdx.write_text(json.dumps(broken), encoding="utf-8")
            failed = self.run_script("check", "--root", root, cdx, spdx)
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
