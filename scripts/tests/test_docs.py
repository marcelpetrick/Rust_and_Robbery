# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests that the documents agree with the code and with each other.

Each check reads files of the source checkout only (no git history), so it
runs in a fresh clone and in a source archive alike.
"""

import re
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent


def read(root, rel):
    return (root / rel).read_text(encoding="utf-8")


def cells(line):
    """The cells of one Markdown table row, stripped."""
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def rows(text):
    """Every table row of a Markdown text, as lists of cells."""
    return [cells(line) for line in text.splitlines() if line.startswith("|")]


def row_of(text, requirement):
    """The table row whose first cell starts with the requirement ID."""
    for row in rows(text):
        if re.match(rf"{re.escape(requirement)}\b", row[0]):
            return " | ".join(row)
    return ""


def section(text, heading):
    """The text under a heading, up to the next heading of any level."""
    lines = text.splitlines()
    start = lines.index(heading) + 1
    end = next(
        (i for i in range(start, len(lines)) if lines[i].startswith("#")),
        len(lines),
    )
    return "\n".join(lines[start:end])


def version_key(text):
    return tuple(int(part) for part in text.split("."))


# Finding 1: the recipe to run one test reaches the end-to-end tests.


def trace_recipe_problems(root=ROOT):
    text = read(root, "docs/traceability.md")
    bullet = next(p for p in text.split("\n- ") if "To run one test" in p)
    return [
        f"recipe lacks {needed!r}"
        for needed in ("--features rr_game/e2e", "1 passed")
        if needed not in bullet
    ]


# Finding 2: the plan marks the current version done.


def plan_version_problems(root=ROOT):
    with (root / "Cargo.toml").open("rb") as cargo:
        current = tomllib.load(cargo)["workspace"]["package"]["version"]
    plan = read(root, "docs/plan.md")
    nodes = re.findall(r"\[v(\d+\.\d+\.\d+)[^\]]*\]:::(\w+)", plan)
    problems = []
    if (current, "done") not in nodes:
        problems.append(f"no done node for v{current}")
    problems += [
        f"v{version} is still active"
        for version, kind in nodes
        if kind == "active" and version_key(version) <= version_key(current)
    ]
    return problems


# Finding 3: the import table of rr_game matches the code.


def strip_test_code(source):
    """Source without comments and without items marked #[cfg(test)]."""
    source = re.sub(r"//[^\n]*", "", source)
    out = []
    pos = 0
    marker = "#[cfg(test)]"
    while (at := source.find(marker, pos)) >= 0:
        out.append(source[pos:at])
        rest = at + len(marker)
        semicolon = source.find(";", rest)
        brace = source.find("{", rest)
        if brace < 0 or 0 <= semicolon < brace:
            pos = semicolon + 1
            continue
        depth = 0
        for i in range(brace, len(source)):
            depth += {"{": 1, "}": -1}.get(source[i], 0)
            if depth == 0:
                pos = i + 1
                break
    out.append(source[pos:])
    return "".join(out)


def production_files(src, module):
    files = [src / f"{module}.rs"] + sorted((src / module).rglob("*.rs"))
    return [
        f
        for f in files
        if f.exists()
        and "tests" not in f.relative_to(src).parts
        and not f.stem.endswith("tests")
        and f.stem != "testing"
    ]


def imported(source, crate):
    """The first path segments after crate:: (also inside use braces)."""
    names = set()
    for match in re.finditer(rf"\b{crate}::(\w+|\{{)", source):
        if match.group(1) != "{":
            names.add(match.group(1))
            continue
        depth, start = 0, match.end() - 1
        for i in range(start, len(source)):
            depth += {"{": 1, "}": -1}.get(source[i], 0)
            if depth == 0:
                inner = source[start + 1 : i]
                break
        flat = re.sub(r"\{[^{}]*\}", "", re.sub(r"\{[^{}]*\}", "", inner))
        names |= {part.split("::")[0].strip() for part in flat.split(",")}
    names.discard("")
    return names


def modules(src):
    """The top-level modules of a crate: its .rs files and its folders."""
    files = {p.stem for p in src.glob("*.rs")}
    return files | {p.name for p in src.iterdir() if p.is_dir()}


def missing_rows(table, game_mods):
    """Modules of rr_game that have no row in the import table."""
    listed = {row[0].strip("`") for row in rows(table)}
    return [
        f"{name} has no row in the import table"
        for name in sorted(game_mods - {"testing"} - listed)
    ]


def architecture_import_problems(root=ROOT):
    game_src = root / "crates/rr_game/src"
    game_mods = modules(game_src) - {"lib", "main"}
    core_mods = modules(root / "crates/rr_core/src") - {"lib"}
    table = section(read(root, "docs/architecture.md"), "### Every import of `rr_game`")
    problems = []
    for row in rows(table):
        name = row[0].strip("`")
        if row[0] != f"`{name}`" or name not in game_mods:
            continue
        source = "".join(
            strip_test_code(f.read_text(encoding="utf-8"))
            for f in production_files(game_src, name)
        )
        for column, crate, known in (
            (3, "crate", game_mods),
            (4, "rr_core", core_mods),
        ):
            listed = {c.strip() for c in row[column].split(",")} - {"—", ""}
            actual = imported(source, crate) & known
            if crate == "crate":
                actual.discard(name)
            if listed != actual:
                problems.append(
                    f"{name} {crate}: listed but not used {sorted(listed - actual)}, "
                    f"used but not listed {sorted(actual - listed)}"
                )
    return problems + missing_rows(table, game_mods)


# Finding 4: a picture the render check passes is not called unverified.


def pending_render_problems(root=ROOT):
    script = read(root, "scripts/e2e_render.sh")
    checked = set()
    for group in re.findall(r'"\$OUT"/\{([^}]*)\}\.png', script):
        checked |= set(group.split(","))
    checked |= set(re.findall(r'"\$OUT/(\w+)\.png"', script))
    problems = []
    for rel in (
        "docs/testing/e2e-plan.md",
        "docs/traceability.md",
        "docs/decisions/0002-owner-wishes.md",
    ):
        for line in read(root, rel).splitlines():
            for name in sorted(checked):
                if f"{name}.png" in line and "not verified" in line:
                    problems.append(f"{rel}: {name}.png is called not verified")
    return problems


# Finding 5: open items of decision 0003 name code that still does it.


def open_item_problems(root=ROOT):
    text = read(root, "docs/decisions/0003-sound-effects.md")
    items = section(text, "## Open items")
    equipment = strip_test_code(read(root, "crates/rr_game/src/equipment.rs"))
    problems = []
    for item in items.split("\n- "):
        if "equipment.rs" in item and "noise" in item and "Noise" not in equipment:
            problems.append("0003 calls equipment.rs a noise sender")
        if "meat throwing" in item and "ImpactKind::Meat" in read(
            root, "crates/rr_game/src/animals/mod.rs"
        ):
            problems.append("0003 says meat throwing has no emitter")
    return problems


# Finding 6: the profiling and gallery rows name the newest record.


def newest_measured_run(root):
    headings = re.findall(
        r"^## (P\w+): (.*)$", read(root, "docs/performance.md"), re.MULTILINE
    )
    return [run for run, title in headings if not title.startswith("code unchanged")][
        -1
    ]


def newest_gallery_release(root):
    found = re.findall(
        r"^## v(\d+\.\d+\.\d+) - published", read(root, "docs/gallery.md"), re.MULTILINE
    )
    return "v" + max(found, key=version_key)


def profiling_and_gallery_problems(root=ROOT):
    trace = read(root, "docs/traceability.md")
    wishes = read(root, "docs/decisions/0002-owner-wishes.md")
    run = re.escape(newest_measured_run(root))
    release = re.escape(newest_gallery_release(root))
    # A run counts when named as a word; a release only as the end of a
    # range ("to v0.5.2"), so "the v0.5.2 section is due" does not count.
    wanted = [
        ("traceability ENG-014", row_of(trace, "ENG-014"), rf"\b{run}\b"),
        ("traceability WISH-046", row_of(trace, "WISH-046"), rf"\b{run}\b"),
        ("0002 WISH-046", row_of(wishes, "WISH-046"), rf"\b{run}\b"),
        ("traceability WISH-055", row_of(trace, "WISH-055"), rf"\bto {release}\b"),
        ("0002 WISH-055", row_of(wishes, "WISH-055"), rf"\bto {release}\b"),
    ]
    return [
        f"{where} does not match {pattern}"
        for where, row, pattern in wanted
        if not re.search(pattern, row)
    ]


# Finding 7: every open deferral is named on the dependency page.


def open_deferral_problems(root=ROOT):
    table = rows(read(root, "docs/maintenance-deferrals.md"))
    status = table[0].index("Status")
    deferred = section(read(root, "docs/dependencies.md"), "## Deferred updates")
    return [
        f"{row[0]} is open but not named under Deferred updates"
        for row in table[2:]
        if row[0].startswith("DEF-") and row[status].startswith("Open")
        if row[0] not in deferred
    ]


# Finding 8: decision 0004 agrees with the README and the pipeline.


def decision_0004_problems(root=ROOT):
    text = read(root, "docs/decisions/0004-end-to-end-tests.md")
    readme = read(root, "README.md")
    pipeline = read(root, "localPipeline.sh")
    problems = []
    if re.search(r"badges? stays?\.", text) and "[![Mutation" not in readme:
        problems.append("0004 keeps a mutation badge the README does not have")
    limit = int(re.search(r"\(\(size < (\d+)\)\) \|\|", pipeline).group(1))
    stated = re.findall(r"under (\d+) (MiB|MB)\b", text)
    for number, unit in stated:
        size = int(number) * (1024 * 1024 if unit == "MiB" else 1000 * 1000)
        if size != limit:
            problems.append(f"0004 says under {number} {unit}, the pipeline {limit}")
    if not stated:
        problems.append("0004 states no clip limit")
    return problems


# Finding 11: every row marked V names a test or a pipeline stage.


TEST_EVIDENCE = re.compile(
    r"::tests::|\btests/\w+\.rs|\be2e_\w+\.rs|\bscripts/tests/test_\w+\.py"
    r"|`(\./)?localPipeline\.sh"
)


def v_row_problems(root=ROOT):
    return [
        f"{row[0]} is V without a named test"
        for row in rows(read(root, "docs/traceability.md"))
        if len(row) > 3 and row[2] == "V" and not TEST_EVIDENCE.search(row[3])
    ]


# Review round 2, finding 1: no passed deadline is still promised.


STAMP = re.compile(r"(\d{4}-\d{2}-\d{2})\s+(\d{2}:\d{2})")


def current_plan(root):
    """The release plan the README names as the list of next steps."""
    readme = " ".join(read(root, "README.md").split())
    return re.search(r"\]\((plans/[^)]+\.md)\) lists the next steps", readme).group(1)


def plan_status(plan):
    """The date and time of the plan's status line, as "YYYY-MM-DD HH:MM"."""
    match = re.search(r"^Status: " + STAMP.pattern, plan, re.MULTILINE)
    return f"{match.group(1)} {match.group(2)}"


def passed_promises(text, now):
    """Sentences that promise a time before now without saying it was missed."""
    flat = " ".join(text.split())
    problems = []
    for match in re.finditer(r"\bbefore " + STAMP.pattern, flat):
        when = f"{match.group(1)} {match.group(2)}"
        start = flat.rfind(". ", 0, match.start()) + 1
        end = flat.find(". ", match.end())
        sentence = flat[start : end if end >= 0 else len(flat)]
        if when < now and "missed" not in sentence.lower():
            problems.append(f"still promises a release before {when}")
    return problems


def passed_time_box_lines(plan, now):
    """Time-box lines whose time has passed but that record no outcome."""
    heading = re.search(
        r"^## Time box \(Berlin time, (\d{4}-\d{2}-\d{2})\)", plan, re.MULTILINE
    )
    if not heading:
        return []
    day = heading.group(1)
    return [
        f"time box {clock} has passed without an outcome"
        for clock, rest in re.findall(
            r"^- (\d{2}:\d{2}): (.*)$", section(plan, heading.group(0)), re.MULTILINE
        )
        if f"{day} {clock}" < now
        and not re.search(r"\b(met|missed)\b", rest, re.IGNORECASE)
    ]


def deadline_problems(root=ROOT):
    rel = current_plan(root)
    plan = read(root, rel)
    now = plan_status(plan)
    problems = []
    state = re.search(r"State on (\d{4}-\d{2}-\d{2})", read(root, "docs/plan.md"))
    measured = re.search(
        r"Measured on (\d{4}-\d{2}-\d{2})", read(root, "docs/coverage.md")
    )
    for where, found in (("docs/plan.md", state), ("docs/coverage.md", measured)):
        if found and found.group(1) > now[:10]:
            problems.append(
                f"{rel} status {now} is older than {where} ({found.group(1)})"
            )
    if state and state.group(1) < now[:10]:
        problems.append(f"docs/plan.md states {state.group(1)}, the plan {now}")
    problems += [f"{rel}: {p}" for p in passed_time_box_lines(plan, now)]
    for doc in (rel, "docs/plan.md", "README.md"):
        problems += [f"{doc}: {p}" for p in passed_promises(read(root, doc), now)]
    return problems


# Review round 2, finding 2: every value of the render switch is documented.


def render_switch_problems(root=ROOT):
    pipeline = read(root, "localPipeline.sh")
    body = re.search(
        r"^render_wanted\(\) \{\n(.*?)^\}", pipeline, re.MULTILINE | re.DOTALL
    )
    if not re.search(r"^\s*1\)", body.group(1), re.MULTILINE):
        return []
    decision = row_of(
        read(root, "docs/decisions/0004-end-to-end-tests.md"), "DEC-E2E-005"
    )
    docs = (
        ("docs/testing/e2e-plan.md", read(root, "docs/testing/e2e-plan.md")),
        ("README.md", read(root, "README.md")),
        ("DEC-E2E-005", decision),
    )
    wanted = (
        ("say that RR_E2E_RENDER=1 fails without a display", r"\b(fails|stops)\b"),
        ("say that CI sets RR_E2E_RENDER=1", r"\bCI\b"),
    )
    return [
        f"{where} does not {claim}"
        for where, text in docs
        for claim, pattern in wanted
        if not any(
            "RR_E2E_RENDER=1" in s and re.search(pattern, s)
            for s in re.split(r"(?<=[.;])\s+", " ".join(text.split()))
        )
    ]


class DocsAgree(unittest.TestCase):
    def test_trace_recipe_runs_e2e(self):
        self.assertEqual(trace_recipe_problems(), [])

    def test_plan_marks_the_current_version_done(self):
        self.assertEqual(plan_version_problems(), [])

    def test_architecture_import_table_matches_code(self):
        self.assertEqual(architecture_import_problems(), [])

    def test_no_pending_render_for_a_checked_picture(self):
        self.assertEqual(pending_render_problems(), [])

    def test_open_items_name_live_code(self):
        self.assertEqual(open_item_problems(), [])

    def test_profiling_and_gallery_rows_are_current(self):
        self.assertEqual(profiling_and_gallery_problems(), [])

    def test_open_deferrals_are_linked(self):
        self.assertEqual(open_deferral_problems(), [])

    def test_decision_0004_matches_readme_and_pipeline(self):
        self.assertEqual(decision_0004_problems(), [])

    def test_v_rows_name_a_test(self):
        self.assertEqual(v_row_problems(), [])

    def test_no_passed_deadline_is_still_promised(self):
        self.assertEqual(deadline_problems(), [])

    def test_render_switch_values_are_documented(self):
        self.assertEqual(render_switch_problems(), [])


class Helpers(unittest.TestCase):
    def test_test_code_and_comments_are_dropped(self):
        source = (
            "use crate::a;\n// crate::b\n#[cfg(test)]\nmod tests {\n"
            "    fn f() { crate::c(); }\n}\n"
            "#[cfg(test)]\nlet x = crate::d();\nuse crate::e;\n"
        )
        self.assertEqual(imported(strip_test_code(source), "crate"), {"a", "e"})

    def test_braced_uses_give_their_first_segments(self):
        source = "use rr_core::{ai::{Mood, Brain}, light, stealth::Noise};"
        self.assertEqual(imported(source, "rr_core"), {"ai", "light", "stealth"})

    def test_version_keys_order_two_digit_minors(self):
        self.assertLess(version_key("0.9.0"), version_key("0.10.0"))

    def test_a_module_without_a_row_is_reported(self):
        table = section(
            read(ROOT, "docs/architecture.md"), "### Every import of `rr_game`"
        )
        without = "\n".join(
            line for line in table.splitlines() if not line.startswith("| `savegame` |")
        )
        mods = {"savegame", "flow", "testing"}
        self.assertEqual(missing_rows(table, mods), [])
        self.assertEqual(
            missing_rows(without, mods), ["savegame has no row in the import table"]
        )

    def test_a_passed_promise_counts_unless_missed(self):
        now = "2026-12-23 09:00"
        self.assertEqual(
            passed_promises("Public before 2026-12-23\n 08:00 Berlin. Next.", now),
            ["still promises a release before 2026-12-23 08:00"],
        )
        self.assertEqual(
            passed_promises("Public before 2026-12-23 08:00; missed.", now), []
        )
        self.assertEqual(passed_promises("Public before 2026-12-23 10:00.", now), [])

    def test_a_passed_time_box_line_needs_an_outcome(self):
        plan = "## Time box (Berlin time, 2026-12-23)\n\n- 03:30: merged.\n- 05:00: Missed.\n- 10:00: due.\n"
        self.assertEqual(
            passed_time_box_lines(plan, "2026-12-23 09:00"),
            ["time box 03:30 has passed without an outcome"],
        )
        self.assertEqual(passed_time_box_lines("# no box", "2026-12-23 09:00"), [])

    def test_a_cell_split_keeps_unicode(self):
        self.assertEqual(cells("| Krähenfeld 🏠 | é |"), ["Krähenfeld 🏠", "é"])


if __name__ == "__main__":
    unittest.main()
