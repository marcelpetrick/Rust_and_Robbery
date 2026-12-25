#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Checks the release SBOMs with the official tools.

  sbom_validate.py FILE.cdx.json FILE.spdx.json

The CycloneDX file must pass the strict CycloneDX 1.5 JSON schema of
cyclonedx-python-lib, and each licence expression in it must be valid against
the SPDX licence list of license-expression. The SPDX file must parse and
validate as SPDX 2.3 with spdx-tools. Runs with the Python of the pinned
environment of tools/sbom, which scripts/release_assets.sh installs.
Done when it prints "sbom validate: ... valid" and exits 0.
"""

import json
import sys
from pathlib import Path

from cyclonedx.schema import SchemaVersion
from cyclonedx.validation.json import JsonStrictValidator
from license_expression import get_spdx_licensing
from spdx_tools.spdx.parser.error import SPDXParsingError
from spdx_tools.spdx.parser.parse_anything import parse_file
from spdx_tools.spdx.validation.document_validator import validate_full_spdx_document


def expressions(part):
    """Every licence expression of a CycloneDX part and its nested parts."""
    for entry in part.get("licenses", []):
        if "expression" in entry:
            yield part.get("name"), entry["expression"]
    for child in part.get("components", []):
        yield from expressions(child)


def schema_message(error):
    """One line per schema error: where it is and what is wrong."""
    detail = getattr(error.data, "message", None) or str(error)
    where = getattr(error.data, "json_path", "")
    return f"CycloneDX 1.5 schema: {where}: {detail}"


def cyclonedx_errors(path):
    text = path.read_text(encoding="utf-8")
    found = JsonStrictValidator(SchemaVersion.V1_5).validate_str(text, all_errors=True)
    errors = [schema_message(error) for error in found or []]
    document = json.loads(text)
    parts = [document.get("metadata", {}).get("component", {})]
    parts += document.get("components", [])
    licensing = get_spdx_licensing()
    for part in parts:
        for name, expression in expressions(part):
            problems = licence_errors(licensing, expression)
            if problems:
                errors.append(f"CycloneDX licence of {name}: {'; '.join(problems)}")
    return errors


def licence_errors(licensing, expression):
    """Why an expression is not valid; license-expression 30.4.4 raises on
    some broken ones (for example "MIT OR") instead of listing the error."""
    try:
        return licensing.validate(expression, strict=True).errors
    except AttributeError:
        return [f"{expression!r} is not a valid SPDX expression"]


def spdx_errors(path):
    try:
        document = parse_file(str(path))
    except SPDXParsingError as error:
        return [f"SPDX parse: {message}" for message in error.get_messages()]
    found = validate_full_spdx_document(document, "SPDX-2.3")
    return [f"SPDX 2.3: {message.validation_message}" for message in found]


def main(argv):
    if len(argv) != 2:
        print("usage: sbom_validate.py FILE.cdx.json FILE.spdx.json", file=sys.stderr)
        return 2
    cdx, spdx = (Path(arg) for arg in argv)
    errors = cyclonedx_errors(cdx) + spdx_errors(spdx)
    for error in errors:
        print(f"sbom validate: {error}", file=sys.stderr)
    if errors:
        return 1
    print(f"sbom validate: {cdx.name} and {spdx.name} are valid")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
