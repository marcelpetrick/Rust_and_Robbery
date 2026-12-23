# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of the coverage scope: test code in production files is not counted."""

import importlib.util
import re
import tempfile
import unittest
from pathlib import Path


def load(name):
    path = Path(__file__).resolve().parent.parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


quality_gate = load("quality_gate")
ROOT = Path(__file__).resolve().parents[2]
# cargo-llvm-cov leaves these files out of its report on its own.
LLVM_COV_TEST_FILE = re.compile(r"(^|/)tests/|(^|/)tests\.rs$|_tests\.rs$")


class Blank(unittest.TestCase):
    def test_strings_comments_and_chars_are_blanked(self):
        src = (
            'let a = "}{ä😀"; // } {\n'
            "/* /* } */ { */ let b = '{'; let c = '\\''; let r = r#\"}\"#;\n"
            "fn f<'a>(x: &'a str) -> char { b'}' as char }\n"
        )
        code = quality_gate.blank(src)
        self.assertEqual(len(code), len(src))
        self.assertEqual(code.count("\n"), 3)
        self.assertEqual(code.count("{"), 1)
        self.assertEqual(code.count("}"), 1)
        self.assertIn("fn f<'a>(x: &'a str)", code)
        self.assertNotIn("😀", code)


class TestItems(unittest.TestCase):
    def test_inline_module_with_nested_braces(self):
        src = (
            "fn live() {}\n#[cfg(test)]\nmod tests {\n"
            '    fn t() { if x { y("}") } }\n}\nfn after() {}\n'
        )
        self.assertEqual(quality_gate.test_items(src), ({2, 3, 4, 5}, [], False))

    def test_statements_and_items_ending_in_a_semicolon(self):
        src = (
            "fn f() {\n    #[cfg(test)]\n    let clock = [0u8; 4];\n    work();\n}\n"
            "#[cfg(test)]\n#[allow(dead_code)]\nconst X: [u8; 2] = [1, 2];\nfn g() {}\n"
        )
        self.assertEqual(quality_gate.test_items(src), ({2, 3, 6, 7, 8}, [], False))

    def test_closure_statement(self):
        src = "    #[cfg(test)]\n    record(|w| {\n        w.runs += 1;\n    });\n    done()\n"
        self.assertEqual(quality_gate.test_items(src), ({1, 2, 3, 4}, [], False))

    def test_out_of_line_module(self):
        src = "#[cfg(test)]\npub(crate) mod testing;\nmod live;\n"
        self.assertEqual(quality_gate.test_items(src), ({1, 2}, ["testing"], False))

    def test_inner_attribute_marks_the_whole_file(self):
        self.assertEqual(
            quality_gate.test_items("#![cfg(test)]\nfn x() {}\n"), (set(), [], True)
        )
        src = "// SPDX-License-Identifier: GPL-3.0-or-later\n#![allow(dead_code)]\n#![cfg(test)]\n"
        self.assertEqual(
            quality_gate.test_items(src + "fn x() {}\n"), (set(), [], True)
        )

    def test_inner_attribute_in_a_module_marks_only_that_module(self):
        src = (
            "pub fn live() { if a { b() } }\n"
            "#[allow(dead_code)]\npub(crate) mod helpers {\n"
            "    #![cfg(test)]\n    fn h() {}\n    fn g() {}\n    mod deep;\n}\n"
            "fn after() {}\n"
        )
        self.assertEqual(
            quality_gate.test_items(src), ({2, 3, 4, 5, 6, 7, 8}, ["deep"], False)
        )

    def test_inner_attribute_in_the_first_module_of_a_file(self):
        src = "mod helpers { #![cfg(test)] fn h() {} }\nfn live() {}\n"
        self.assertEqual(quality_gate.test_items(src), ({1}, [], False))

    def test_unclosed_item_is_an_error(self):
        with self.assertRaises(ValueError):
            quality_gate.test_items("#[cfg(test)]\nmod tests {\n")


class Scope(unittest.TestCase):
    def test_test_only_files_and_their_children(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "crates" / "a" / "src"
            (src / "testing").mkdir(parents=True)
            files = {
                "lib.rs": "#[cfg(test)]\nmod testing;\nmod live;\n#[cfg(test)]\nmod tests {\n}\n",
                "testing.rs": "pub mod helper;\n",
                "testing/helper.rs": "pub fn h() {}\n",
                "live.rs": "pub fn l() {}\n",
            }
            for name, text in files.items():
                (src / name).write_text(text, encoding="utf-8")
            src = src.resolve()
            whole, partial = quality_gate.test_scope(Path(tmp))
            self.assertEqual(whole, {src / "testing.rs", src / "testing" / "helper.rs"})
            self.assertEqual(partial, {src / "lib.rs": {1, 2, 4, 5, 6}})

    def test_missing_module_file_is_an_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "crates" / "a" / "src"
            src.mkdir(parents=True)
            (src / "lib.rs").write_text("#[cfg(test)]\nmod gone;\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                quality_gate.test_scope(Path(tmp))


class RealTree(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.whole, cls.partial = quality_gate.test_scope(ROOT)

    def sources(self):
        return sorted(ROOT.glob("crates/*/src/**/*.rs"))

    def test_every_unit_test_is_out_of_the_production_scope(self):
        loose = []
        for path in self.sources():
            rel = path.relative_to(ROOT).as_posix()
            if path in self.whole or LLVM_COV_TEST_FILE.search(rel):
                continue
            code = quality_gate.blank(path.read_text(encoding="utf-8"))
            dropped = self.partial.get(path, set())
            for m in re.finditer(r"#\s*\[\s*test\s*\]", code):
                line = code.count("\n", 0, m.start()) + 1
                if line not in dropped:
                    loose.append(f"{rel}:{line}")
        self.assertEqual(loose, [])

    def test_brackets_balance_after_blanking(self):
        for path in self.sources():
            code = quality_gate.blank(path.read_text(encoding="utf-8"))
            depth = 0
            for ch in code:
                depth += ch in "([{"
                depth -= ch in ")]}"
                self.assertGreaterEqual(depth, 0, path)
            self.assertEqual(depth, 0, path)

    def test_the_test_helper_module_is_test_only(self):
        self.assertIn(ROOT / "crates/rr_game/src/testing.rs", self.whole)


if __name__ == "__main__":
    unittest.main()
