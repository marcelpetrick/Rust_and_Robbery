#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""The SBOMs of a release target, in CycloneDX and in SPDX.

cargo-cyclonedx lists the crates. This script adds what it cannot see and
derives the SPDX file from the result, so both files always name the same
parts. It uses only the Python standard library.

  sbom.py complete --root DIR RAW.cdx.json OUT.cdx.json
      Adds the files built into the program (the fonts of FONT_DIR and the
      scanned textures of TEXTURE_DIR, read from the files and their
      SOURCES.md records), writes every licence as a normalised SPDX
      expression and replaces the build folder in every reference.
  sbom.py spdx --namespace-base URL IN.cdx.json OUT.spdx.json
      Writes the SPDX 2.3 JSON twin of a completed CycloneDX file. Unknown
      data reads NOASSERTION; nothing is guessed.
  sbom.py check --root DIR IN.cdx.json IN.spdx.json
      Fails (exit 1) on a broken or incomplete pair: a part missing on one
      side, a relationship end that does not exist, an invalid licence, a
      missing hash or bundled file, or a build folder left in a file.

Done when each step prints its "sbom <step>:" line and exits 0.
"""

import argparse
import copy
import hashlib
import json
import re
import struct
import sys
from collections import Counter
from pathlib import Path

FONT_DIR = "crates/rr_game/assets/fonts"
TEXTURE_DIR = "crates/rr_game/assets/textures"

# How the SOURCES.md records spell a licence, and its SPDX identifier.
RECORD_LICENCES = {"CC0 1.0": "CC0-1.0", "CC0-1.0": "CC0-1.0", "OFL-1.1": "OFL-1.1"}
# The sentence a licence file must hold for the identifier its record gives.
LICENCE_TEXTS = {"OFL-1.1": "SIL Open Font License, Version 1.1"}
TEXTURE_MAPS = {"color": "colour map", "normal": "normal map", "rough": "roughness map"}

CRATES_IO = (
    "registry+https://github.com/rust-lang/crates.io-index#",
    "registry+sparse+https://index.crates.io/#",
)
PURPOSES = {
    "application": "APPLICATION",
    "framework": "FRAMEWORK",
    "library": "LIBRARY",
    "container": "CONTAINER",
    "operating-system": "OPERATING-SYSTEM",
    "device": "DEVICE",
    "firmware": "FIRMWARE",
    "file": "FILE",
}
NOASSERTION = "NOASSERTION"
TOOL_NAME = "rust_and_robbery-sbom.py"
SHA256 = re.compile(r"^[0-9a-f]{64}$")
UUID = re.compile(
    r"^urn:uuid:([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$"
)
SPDX_ID = re.compile(r"^SPDXRef-[A-Za-z0-9.-]+$")
LICENCE_ID = re.compile(
    r"^(?:(?:DocumentRef-[A-Za-z0-9.-]+:)?LicenseRef-[A-Za-z0-9.-]+"
    r"|[A-Za-z0-9][A-Za-z0-9.-]*\+?)$"
)
EXCEPTION_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9.-]*$")
OPERATORS = ("AND", "OR", "WITH")


# ---- Licence expressions ---------------------------------------------------


def licence_tokens(text):
    """The tokens of an expression; a cargo list "A/B" becomes "(A OR B)"."""
    tokens = []
    for token in re.findall(r"\(|\)|[^\s()]+", text):
        if "/" in token and token != "/":
            names = token.split("/")
            if not all(names):
                raise ValueError(f"licence {text!r}: empty name in {token!r}")
            tokens += ["(", *" OR ".join(names).split(" "), ")"]
        else:
            tokens.append(token.upper() if token.upper() in OPERATORS else token)
    return tokens


class LicenceParser:
    """Reads an SPDX expression into a tree: or, and, with and id nodes."""

    def __init__(self, text):
        self.text = text
        self.tokens = licence_tokens(text)
        self.at = 0

    def fail(self, why):
        raise ValueError(f"licence {self.text!r}: {why}")

    def peek(self):
        return self.tokens[self.at] if self.at < len(self.tokens) else None

    def take(self):
        token = self.peek()
        if token is None:
            self.fail("ends too early")
        self.at += 1
        return token

    def parse(self):
        tree = self.expression()
        if self.peek() is not None:
            self.fail(f"unexpected {self.peek()!r}")
        return tree

    def expression(self):
        terms = [self.conjunction()]
        while self.peek() == "OR":
            self.take()
            terms.append(self.conjunction())
        return terms[0] if len(terms) == 1 else ("or", terms)

    def conjunction(self):
        terms = [self.term()]
        while self.peek() == "AND":
            self.take()
            terms.append(self.term())
        return terms[0] if len(terms) == 1 else ("and", terms)

    def term(self):
        token = self.take()
        if token == "(":
            tree = self.expression()
            if self.take() != ")":
                self.fail("missing ')'")
            return tree
        if token in OPERATORS or token == ")" or not LICENCE_ID.match(token):
            self.fail(f"{token!r} is not a licence identifier")
        if self.peek() == "WITH":
            self.take()
            exception = self.take()
            if not EXCEPTION_ID.match(exception) or exception in OPERATORS:
                self.fail(f"{exception!r} is not an exception identifier")
            return ("with", token, exception)
        return ("id", token)


def licence_text(tree, inside_and=False):
    kind = tree[0]
    if kind == "id":
        return tree[1]
    if kind == "with":
        return f"{tree[1]} WITH {tree[2]}"
    if kind == "and":
        return " AND ".join(licence_text(term, True) for term in tree[1])
    text = " OR ".join(licence_text(term) for term in tree[1])
    return f"({text})" if inside_and else text


def normalise_licence(text):
    """A valid SPDX expression in one spelling: single spaces, upper-case
    operators, brackets only where AND would bind an OR. Raises ValueError."""
    return licence_text(LicenceParser(text).parse())


def record_licence(text):
    """The SPDX identifier of a licence as a SOURCES.md record writes it."""
    try:
        return RECORD_LICENCES[text.strip()]
    except KeyError:
        raise ValueError(f"unknown licence in a record: {text!r}") from None


# ---- Files built into the program -----------------------------------------


def sha256_hex(data):
    return hashlib.sha256(data).hexdigest()


def unwrap(cell):
    cell = cell.strip()
    for left, right in (("`", "`"), ("<", ">")):
        if len(cell) > 1 and cell.startswith(left) and cell.endswith(right):
            cell = cell[1:-1]
    return cell


def table_rows(text, first_header, where):
    """The rows of the Markdown table whose header starts with first_header,
    as dicts from header to cell."""
    lines = text.splitlines()
    for index, line in enumerate(lines):
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if line.startswith("|") and cells[0] == first_header:
            rows = []
            for row in lines[index + 2 :]:
                if not row.startswith("|"):
                    break
                values = [unwrap(c) for c in row.strip().strip("|").split("|")]
                rows.append(dict(zip(cells, values)))
            return rows
    raise ValueError(f"{where}: no table with the column {first_header!r}")


def record_supplier(text, where):
    match = re.search(
        r"come from (?P<name>[^()<>]+?) \(<(?P<url>https?://[^>]+)>\)", text
    )
    if not match:
        raise ValueError(f"{where}: no sentence 'come from <name> (<url>)'")
    return {"name": match["name"], "url": [match["url"]]}


def font_names(data, where):
    """The Windows (platform 3) strings of the name table of a TrueType font."""
    try:
        count = struct.unpack_from(">H", data, 4)[0]
        for index in range(count):
            tag, _, offset, _ = struct.unpack_from(">4sIII", data, 12 + 16 * index)
            if tag != b"name":
                continue
            _, records, strings = struct.unpack_from(">3H", data, offset)
            names = {}
            for record in range(records):
                platform, _, language, name_id, length, start = struct.unpack_from(
                    ">6H", data, offset + 6 + 12 * record
                )
                begin = offset + strings + start
                if platform == 3 and (name_id not in names or language == 0x409):
                    names[name_id] = data[begin : begin + length].decode("utf-16-be")
            return names
    except (struct.error, UnicodeDecodeError) as error:
        raise ValueError(f"{where}: unreadable font ({error})") from None
    raise ValueError(f"{where}: the font has no name table")


def matched_records(files, rows, key, where):
    """Fails on a file without a record or a record without a file."""
    names = {row[key] for row in rows}
    missing = sorted(set(files) - names)
    if missing:
        raise ValueError(f"{where}: no record for {', '.join(missing)}")
    extra = sorted(names - set(files))
    if extra:
        raise ValueError(f"{where}: no file for the record of {', '.join(extra)}")


def notice_lines(statement):
    """The copyright lines at the top of a licence file, before its text."""
    lines = []
    for line in statement.splitlines():
        if line.startswith("Copyright"):
            lines.append(line.strip())
        elif line.strip():
            break
    return lines


def font_parts(root):
    """One part per font of FONT_DIR, from the file, its licence file and
    the row of FONT_DIR/SOURCES.md."""
    folder = Path(root) / FONT_DIR
    where = f"{FONT_DIR}/SOURCES.md"
    text = (folder / "SOURCES.md").read_text(encoding="utf-8")
    supplier = record_supplier(text, where)
    rows = table_rows(text, "File", where)
    files = sorted(path.name for path in folder.glob("*.ttf"))
    matched_records(files, rows, "File", where)
    parts = []
    for row in sorted(rows, key=lambda row: row["File"]):
        name = row["File"]
        data = (folder / name).read_bytes()
        licence = record_licence(row["License"])
        licence_file = folder / row["License file"]
        statement = licence_file.read_text(encoding="utf-8")
        if LICENCE_TEXTS.get(licence, "\0") not in statement:
            raise ValueError(
                f"{licence_file.name} does not state the licence {licence}"
            )
        names = font_names(data, name)
        part = {"type": "file", "bom-ref": f"file:{FONT_DIR}/{name}", "name": name}
        version = re.sub(r"(?i)^version\s*", "", names.get(5, "").strip())
        if version:
            part["version"] = version
        author = names.get(9) or names.get(8)
        if author:
            part["author"] = author.strip()
        part["supplier"] = supplier
        part["description"] = f"The font {row['Font']}, built into the program."
        part["hashes"] = [{"alg": "SHA-256", "content": sha256_hex(data)}]
        part["licenses"] = [{"expression": licence}]
        copyright_lines = notice_lines(statement)
        if copyright_lines:
            part["copyright"] = "\n".join(copyright_lines)
        part["externalReferences"] = [{"type": "distribution", "url": row["Source"]}]
        parts.append(part)
    return parts


def texture_parts(root):
    """One part per scanned texture of TEXTURE_DIR, joined by its set name to
    the row of TEXTURE_DIR/SOURCES.md."""
    folder = Path(root) / TEXTURE_DIR
    where = f"{TEXTURE_DIR}/SOURCES.md"
    text = (folder / "SOURCES.md").read_text(encoding="utf-8")
    supplier = record_supplier(text, where)
    rows = {row["Name"]: row for row in table_rows(text, "Name", where)}
    files = sorted(path.name for path in folder.glob("*.jpg"))
    sets = {}
    for name in files:
        match = re.fullmatch(r"(.+)_(color|normal|rough)\.jpg", name)
        if not match:
            raise ValueError(f"{where}: {name} is not <set>_color, _normal or _rough")
        sets.setdefault(match[1], []).append(name)
    unknown = [name for name in files if name.rsplit("_", 1)[0] not in rows]
    if unknown:
        raise ValueError(f"{where}: no record for {', '.join(unknown)}")
    empty = sorted(set(rows) - set(sets))
    if empty:
        raise ValueError(f"{where}: no file for the record of {', '.join(empty)}")
    parts = []
    for name in files:
        stem, kind = name[: -len(".jpg")].rsplit("_", 1)
        row = rows[stem]
        asset = row["ambientCG asset"]
        parts.append(
            {
                "type": "file",
                "bom-ref": f"file:{TEXTURE_DIR}/{name}",
                "name": name,
                "supplier": supplier,
                "description": (
                    f"The {TEXTURE_MAPS[kind]} of the photo scan {asset}, resized and "
                    "built into the program."
                ),
                "hashes": [
                    {
                        "alg": "SHA-256",
                        "content": sha256_hex((folder / name).read_bytes()),
                    }
                ],
                "licenses": [{"expression": record_licence(row["License"])}],
                "externalReferences": [{"type": "website", "url": row["Page"]}],
            }
        )
    return parts


def bundled_parts(root):
    return font_parts(root) + texture_parts(root)


# ---- Walking a CycloneDX file ---------------------------------------------


def all_parts(cdx):
    """(part, parent bom-ref) for the root, the components and every nested
    component, in document order."""
    found = []

    def visit(part, parent):
        found.append((part, parent))
        for child in part.get("components", []):
            visit(child, part.get("bom-ref"))

    root = cdx.get("metadata", {}).get("component")
    if root:
        visit(root, None)
    for part in cdx.get("components", []):
        visit(part, None)
    return found


def part_label(part):
    return f"{part.get('name')}@{part.get('version', '-')}"


def part_licence(part):
    """The licence expression of a part as written, or None."""
    entries = part.get("licenses") or []
    if len(entries) != 1:
        return None
    entry = entries[0]
    if "expression" in entry:
        return entry["expression"]
    licence = entry.get("license", {})
    return licence.get("id") or licence.get("name")


def part_sha256(part):
    for entry in part.get("hashes", []):
        if entry.get("alg") == "SHA-256":
            return entry.get("content")
    return None


def external_url(part, kind):
    for entry in part.get("externalReferences", []):
        if entry.get("type") == kind:
            return entry.get("url")
    return None


def root_forms(root):
    """The build folder as written and resolved, without a trailing slash."""
    forms = {str(Path(root)), str(Path(root).resolve())}
    return sorted(form.rstrip("/") for form in forms if form not in ("", "/"))


def relative_refs(value, roots):
    """Every "path+file://<root>/x" in value, written "path+file:x"."""
    if isinstance(value, dict):
        return {key: relative_refs(item, roots) for key, item in value.items()}
    if isinstance(value, list):
        return [relative_refs(item, roots) for item in value]
    if isinstance(value, str):
        for root in roots:
            for prefix, short in (
                (f"path+file://{root}/", "path+file:"),
                (f"path+file://{root}#", "path+file:.#"),
            ):
                if value.startswith(prefix):
                    return short + value[len(prefix) :]
    return value


def complete(raw, root):
    """The CycloneDX file of cargo-cyclonedx with the bundled files added,
    licences normalised and no build folder left in it."""
    cdx = relative_refs(copy.deepcopy(raw), root_forms(root))
    for part, _ in all_parts(cdx):
        if str(part.get("bom-ref", "")).startswith("path+file:"):
            # A local crate has no registry, and its purl only names the folder.
            part.pop("purl", None)
        if "licenses" in part:
            if len(part["licenses"]) != 1:
                raise ValueError(f"{part_label(part)}: more than one licence entry")
            part["licenses"] = [
                {"expression": normalise_licence(part_licence(part) or "")}
            ]
    refs = {part.get("bom-ref") for part, _ in all_parts(cdx)}
    bundled = bundled_parts(root)
    for part in bundled:
        if part["bom-ref"] in refs:
            raise ValueError(f"{part['bom-ref']} is already listed")
    cdx.setdefault("components", []).extend(bundled)
    tools = cdx["metadata"].setdefault("tools", [])
    tool = {"name": TOOL_NAME}
    if isinstance(tools, dict):
        tools.setdefault("components", []).append({"type": "application", **tool})
    else:
        tools.append(tool)
    root_ref = cdx["metadata"]["component"]["bom-ref"]
    dependencies = cdx.setdefault("dependencies", [])
    entry = next((d for d in dependencies if d.get("ref") == root_ref), None)
    if entry is None:
        entry = {"ref": root_ref, "dependsOn": []}
        dependencies.insert(0, entry)
    entry.setdefault("dependsOn", []).extend(part["bom-ref"] for part in bundled)
    dependencies.extend({"ref": part["bom-ref"], "dependsOn": []} for part in bundled)
    return cdx


# ---- SPDX ------------------------------------------------------------------


def spdx_ids(parts):
    """A unique SPDXID for each bom-ref, from name and version."""
    ids, used = {}, set()
    for part, _ in parts:
        label = part.get("name", "part")
        if part.get("version"):
            label += "-" + part["version"]
        base = "SPDXRef-" + re.sub(r"[^A-Za-z0-9.-]", "-", label)
        spdx_id, number = base, 1
        while spdx_id in used:
            number += 1
            spdx_id = f"{base}-{number}"
        used.add(spdx_id)
        ids[part["bom-ref"]] = spdx_id
    return ids


def download_location(part):
    url = external_url(part, "distribution")
    if url:
        return url
    ref = part.get("bom-ref", "")
    for prefix in CRATES_IO:
        if ref.startswith(prefix) and part.get("version"):
            return f"https://crates.io/api/v1/crates/{part['name']}/{part['version']}/download"
    return NOASSERTION


def spdx_package(part, spdx_id):
    package = {"SPDXID": spdx_id, "name": part["name"]}
    if part.get("version"):
        package["versionInfo"] = part["version"]
    ref = part.get("bom-ref", "")
    if ref.startswith("file:"):
        package["packageFileName"] = ref[len("file:") :]
    supplier = part.get("supplier", {}).get("name")
    package["supplier"] = f"Organization: {supplier}" if supplier else NOASSERTION
    package["downloadLocation"] = download_location(part)
    package["filesAnalyzed"] = False
    sha = part_sha256(part)
    if sha:
        package["checksums"] = [{"algorithm": "SHA256", "checksumValue": sha}]
    homepage = external_url(part, "website")
    if homepage:
        package["homepage"] = homepage
    package["licenseConcluded"] = NOASSERTION
    package["licenseDeclared"] = part_licence(part) or NOASSERTION
    package["copyrightText"] = part.get("copyright") or NOASSERTION
    if part.get("description"):
        package["description"] = part["description"]
    if part.get("author"):
        # Cargo authors are often several people in one line; SPDX names one
        # originator, so the line is kept as written here.
        package["comment"] = f"Author: {part['author']}"
    if part.get("purl"):
        package["externalRefs"] = [
            {
                "referenceCategory": "PACKAGE-MANAGER",
                "referenceType": "purl",
                "referenceLocator": part["purl"],
            }
        ]
    package["primaryPackagePurpose"] = PURPOSES.get(part.get("type"), "OTHER")
    return package


def cyclonedx_tools(cdx):
    tools = cdx.get("metadata", {}).get("tools", [])
    if isinstance(tools, dict):
        tools = tools.get("components", [])
    return [
        (
            f"Tool: {tool['name']}-{tool['version']}"
            if tool.get("version")
            else f"Tool: {tool['name']}"
        )
        for tool in tools
    ]


def to_spdx(cdx, name, namespace_base):
    """The SPDX 2.3 document of a completed CycloneDX file."""
    match = UUID.match(cdx.get("serialNumber", ""))
    if not match:
        raise ValueError("the CycloneDX file has no urn:uuid serialNumber")
    stamp = re.match(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)", cdx["metadata"]["timestamp"])
    if not stamp:
        raise ValueError("the CycloneDX file has no timestamp")
    parts = all_parts(cdx)
    ids = spdx_ids(parts)
    relationships = [
        {
            "spdxElementId": "SPDXRef-DOCUMENT",
            "relationshipType": "DESCRIBES",
            "relatedSpdxElement": ids[cdx["metadata"]["component"]["bom-ref"]],
        }
    ]
    for part, parent in parts:
        if parent is not None:
            relationships.append(
                {
                    "spdxElementId": ids[parent],
                    "relationshipType": "CONTAINS",
                    "relatedSpdxElement": ids[part["bom-ref"]],
                }
            )
    for entry in cdx.get("dependencies", []):
        for target in entry.get("dependsOn", []):
            if entry["ref"] not in ids or target not in ids:
                raise ValueError(f"dependency {entry['ref']} -> {target}: unknown part")
            relationships.append(
                {
                    "spdxElementId": ids[entry["ref"]],
                    "relationshipType": "DEPENDS_ON",
                    "relatedSpdxElement": ids[target],
                }
            )
    return {
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": name,
        "documentNamespace": f"{namespace_base.rstrip('/')}/{name}-{match[1]}",
        "creationInfo": {
            "created": stamp[1] + "Z",
            "creators": cyclonedx_tools(cdx),
            "comment": "Derived from the CycloneDX SBOM of the same release asset.",
        },
        "packages": [spdx_package(part, ids[part["bom-ref"]]) for part, _ in parts],
        "relationships": relationships,
    }


# ---- Checks ----------------------------------------------------------------


def licence_problem(text):
    """Why a licence expression is not valid and normalised, or None."""
    if not text:
        return "no licence"
    try:
        normal = normalise_licence(text)
    except ValueError as error:
        return str(error)
    return None if normal == text else f"licence {text!r} is not written as {normal!r}"


def build_path_problems(text, root, which):
    problems = [
        f"{which}: build path {form} in the file"
        for form in root_forms(root)
        if form in text
    ]
    if "file://" in text:
        problems.append(f"{which}: build path 'file://' in the file")
    return problems


def check_cyclonedx(cdx, root):
    errors = []
    if cdx.get("bomFormat") != "CycloneDX" or cdx.get("specVersion") != "1.5":
        errors.append("CycloneDX: bomFormat must be CycloneDX and specVersion 1.5")
    if not UUID.match(cdx.get("serialNumber", "")):
        errors.append("CycloneDX: serialNumber is not a urn:uuid")
    parts = all_parts(cdx)
    if (
        not parts
        or parts[0][1] is not None
        or "component" not in cdx.get("metadata", {})
    ):
        return errors + ["CycloneDX: no metadata.component"]
    refs = Counter(part.get("bom-ref") for part, _ in parts)
    errors += [
        f"CycloneDX: bom-ref {ref!r} is not unique"
        for ref, n in refs.items()
        if n > 1 or not ref
    ]
    by_ref = {part.get("bom-ref"): part for part, _ in parts}
    for part, _ in parts:
        label = part_label(part)
        problem = (
            licence_problem(part_licence(part))
            if len(part.get("licenses") or []) == 1
            else "no single licence"
        )
        if problem:
            errors.append(f"CycloneDX: {label}: {problem}")
        needs_hash = part.get("type") == "file" or str(part.get("bom-ref")).startswith(
            "registry+"
        )
        if needs_hash and not SHA256.match(part_sha256(part) or ""):
            errors.append(f"CycloneDX: {label}: no SHA-256")
    root_ref = parts[0][0].get("bom-ref")
    root_needs = set()
    for entry in cdx.get("dependencies", []):
        for ref in [entry.get("ref"), *entry.get("dependsOn", [])]:
            if ref not in by_ref:
                errors.append(f"CycloneDX: dependency on {ref!r}, which is not a part")
        if entry.get("ref") == root_ref:
            root_needs = set(entry.get("dependsOn", []))
    try:
        expected = bundled_parts(root)
    except (OSError, ValueError) as error:
        return errors + [f"bundled files: {error}"]
    for want in expected:
        have = by_ref.get(want["bom-ref"])
        if have is None:
            errors.append(f"CycloneDX: the bundled file {want['name']} is missing")
        elif part_sha256(have) != part_sha256(want) or part_licence(
            have
        ) != part_licence(want):
            errors.append(
                f"CycloneDX: {want['name']} differs from the file or its record"
            )
        if want["bom-ref"] not in root_needs:
            errors.append(f"CycloneDX: the program does not depend on {want['name']}")
    return errors + build_path_problems(
        json.dumps(cdx, ensure_ascii=False), root, "CycloneDX"
    )


def check_spdx(spdx, root):
    errors = []
    for key, want in (
        ("spdxVersion", "SPDX-2.3"),
        ("dataLicense", "CC0-1.0"),
        ("SPDXID", "SPDXRef-DOCUMENT"),
    ):
        if spdx.get(key) != want:
            errors.append(f"SPDX: {key} must be {want}")
    if not spdx.get("name"):
        errors.append("SPDX: the document has no name")
    if not re.match(r"^https?://[^\s#]+$", spdx.get("documentNamespace", "")):
        errors.append("SPDX: documentNamespace is not an absolute URI without '#'")
    info = spdx.get("creationInfo", {})
    if not re.match(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$", info.get("created", "")):
        errors.append("SPDX: creationInfo created is not YYYY-MM-DDThh:mm:ssZ")
    creators = info.get("creators") or []
    if not creators or not all(
        re.match(r"^(Person|Organization|Tool): \S", c) for c in creators
    ):
        errors.append("SPDX: creationInfo creators are missing or malformed")
    packages = spdx.get("packages", [])
    ids = Counter(package.get("SPDXID") for package in packages)
    for spdx_id, count in ids.items():
        if count > 1:
            errors.append(f"SPDX: SPDXID {spdx_id} is not unique")
        if not SPDX_ID.match(spdx_id or ""):
            errors.append(f"SPDX: SPDXID {spdx_id} is not valid")
    for package in packages:
        label = f"{package.get('name')}@{package.get('versionInfo', '-')}"
        declared = package.get("licenseDeclared")
        problem = licence_problem(declared) if declared != NOASSERTION else None
        if problem:
            errors.append(f"SPDX: {label}: {problem}")
        if (
            not package.get("downloadLocation")
            or package.get("filesAnalyzed") is not False
        ):
            errors.append(
                f"SPDX: {label}: needs downloadLocation and filesAnalyzed false"
            )
        for checksum in package.get("checksums", []):
            if checksum.get("algorithm") != "SHA256" or not SHA256.match(
                checksum.get("checksumValue", "")
            ):
                errors.append(f"SPDX: {label}: bad checksum")
    known = set(ids) | {"SPDXRef-DOCUMENT"}
    describes = []
    for relation in spdx.get("relationships", []):
        for end in (relation.get("spdxElementId"), relation.get("relatedSpdxElement")):
            if end not in known:
                errors.append(f"SPDX: relationship end {end} does not exist")
        if (
            relation.get("spdxElementId") == "SPDXRef-DOCUMENT"
            and relation.get("relationshipType") == "DESCRIBES"
        ):
            describes.append(relation)
    if len(describes) != 1:
        errors.append("SPDX: the document must DESCRIBE exactly one package")
    return errors + build_path_problems(
        json.dumps(spdx, ensure_ascii=False), root, "SPDX"
    )


def cdx_key(part):
    return (
        part.get("name"),
        part.get("version"),
        PURPOSES.get(part.get("type"), "OTHER"),
        part_sha256(part),
        part_licence(part) or NOASSERTION,
        part.get("purl"),
    )


def spdx_key(package):
    sha = next(
        (
            c.get("checksumValue")
            for c in package.get("checksums", [])
            if c.get("algorithm") == "SHA256"
        ),
        None,
    )
    purl = next(
        (
            r.get("referenceLocator")
            for r in package.get("externalRefs", [])
            if r.get("referenceType") == "purl"
        ),
        None,
    )
    return (
        package.get("name"),
        package.get("versionInfo"),
        package.get("primaryPackagePurpose"),
        sha,
        package.get("licenseDeclared"),
        purl,
    )


def show(key):
    return f"{key[0]} {key[1] or ''}".strip()


def check_pair(cdx, spdx):
    errors = []
    parts = all_parts(cdx)
    cdx_keys = Counter(cdx_key(part) for part, _ in parts)
    spdx_keys = Counter(spdx_key(package) for package in spdx.get("packages", []))
    errors += [
        f"part only in the CycloneDX file: {show(k)}"
        for k in sorted(cdx_keys - spdx_keys, key=str)
    ]
    errors += [
        f"part only in the SPDX file: {show(k)}"
        for k in sorted(spdx_keys - cdx_keys, key=str)
    ]
    if any(n > 1 for n in cdx_keys.values()) or any(n > 1 for n in spdx_keys.values()):
        return errors + ["two parts share name, version, kind, hash, licence and purl"]
    by_ref = {part.get("bom-ref"): cdx_key(part) for part, _ in parts}
    by_id = {
        package.get("SPDXID"): spdx_key(package) for package in spdx.get("packages", [])
    }
    want = {
        ("CONTAINS", by_ref[parent], cdx_key(part))
        for part, parent in parts
        if parent is not None
    }
    for entry in cdx.get("dependencies", []):
        for target in entry.get("dependsOn", []):
            if entry.get("ref") in by_ref and target in by_ref:
                want.add(("DEPENDS_ON", by_ref[entry["ref"]], by_ref[target]))
    have = {
        (
            r["relationshipType"],
            by_id[r["spdxElementId"]],
            by_id[r["relatedSpdxElement"]],
        )
        for r in spdx.get("relationships", [])
        if r.get("relationshipType") in ("CONTAINS", "DEPENDS_ON")
        and r.get("spdxElementId") in by_id
        and r.get("relatedSpdxElement") in by_id
    }
    errors += [
        f"{kind} missing in the SPDX file: {show(a)} -> {show(b)}"
        for kind, a, b in sorted(want - have, key=str)
    ]
    errors += [
        f"{kind} only in the SPDX file: {show(a)} -> {show(b)}"
        for kind, a, b in sorted(have - want, key=str)
    ]
    return errors


def check(cdx, spdx, root):
    """Every problem of a CycloneDX and SPDX pair; empty when both are sound."""
    return check_cyclonedx(cdx, root) + check_spdx(spdx, root) + check_pair(cdx, spdx)


# ---- Command line ----------------------------------------------------------


def read_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def write_json(path, data):
    Path(path).write_text(
        json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )


def document_name(path):
    name = Path(path).name
    for suffix in ("-sbom.spdx.json", ".spdx.json", ".json"):
        if name.endswith(suffix):
            return name[: -len(suffix)]
    return name


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    steps = parser.add_subparsers(dest="step", required=True)
    step = steps.add_parser("complete")
    step.add_argument("--root", required=True, type=Path)
    step.add_argument("raw", type=Path)
    step.add_argument("out", type=Path)
    step = steps.add_parser("spdx")
    step.add_argument("--namespace-base", required=True)
    step.add_argument("cdx", type=Path)
    step.add_argument("out", type=Path)
    step = steps.add_parser("check")
    step.add_argument("--root", required=True, type=Path)
    step.add_argument("cdx", type=Path)
    step.add_argument("spdx", type=Path)
    args = parser.parse_args(argv)
    try:
        if args.step == "complete":
            cdx = complete(read_json(args.raw), args.root)
            write_json(args.out, cdx)
            files = sum(1 for part, _ in all_parts(cdx) if part.get("type") == "file")
            print(
                f"sbom complete: {args.out}: {len(all_parts(cdx))} parts, {files} bundled files"
            )
        elif args.step == "spdx":
            spdx = to_spdx(
                read_json(args.cdx), document_name(args.out), args.namespace_base
            )
            write_json(args.out, spdx)
            print(
                f"sbom spdx: {args.out}: {len(spdx['packages'])} packages, {len(spdx['relationships'])} relationships"
            )
        else:
            cdx, spdx = read_json(args.cdx), read_json(args.spdx)
            errors = check(cdx, spdx, args.root)
            for error in errors:
                print(f"sbom check: {error}", file=sys.stderr)
            if errors:
                return 1
            edges = sum(
                len(entry.get("dependsOn", [])) for entry in cdx.get("dependencies", [])
            )
            files = sum(1 for part, _ in all_parts(cdx) if part.get("type") == "file")
            print(
                f"sbom check: {args.cdx.name} and {args.spdx.name} name the same "
                f"{len(all_parts(cdx))} parts, {edges} dependency edges, {files} bundled files"
            )
    except (OSError, ValueError, KeyError) as error:
        print(f"sbom {args.step}: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
