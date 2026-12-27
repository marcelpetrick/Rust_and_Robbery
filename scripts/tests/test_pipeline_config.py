# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of the pipeline and workflow settings that the scripts rely on."""

import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def read(rel):
    return (ROOT / rel).read_text(encoding="utf-8")


class CoverageExclusions(unittest.TestCase):
    def test_the_fixed_regex_matches_exactly_the_documented_files(self):
        script = read("localPipeline.sh")
        m = re.search(r"^readonly COVERAGE_EXCLUDE='([^']+)'$", script, re.MULTILINE)
        self.assertIsNotNone(m, "COVERAGE_EXCLUDE must be a fixed, single-quoted value")
        regex = re.compile(m[1])
        table = read("docs/coverage.md").split("## Exclusions", 1)[1]
        documented = set(re.findall(r"^\| `(crates/[^`]+)` \|", table, re.MULTILINE))
        matched = {
            p.relative_to(ROOT).as_posix()
            for p in ROOT.glob("crates/*/src/**/*.rs")
            if regex.search(p.relative_to(ROOT).as_posix())
        }
        self.assertEqual(matched, documented)
        self.assertNotIn("${COVERAGE_EXCLUDE", script)


class Actionlint(unittest.TestCase):
    def test_the_download_is_checked_against_a_pinned_sha256(self):
        script = read("localPipeline.sh")
        self.assertRegex(script, r'ACTIONLINT_SHA256="[0-9a-f]{64}"')
        self.assertIn("sha256sum -c", script)
        self.assertNotRegex(script, r"curl[^\n]*\|\s*tar")


class LockedTools(unittest.TestCase):
    def test_no_tool_is_resolved_at_run_time(self):
        for rel in [
            "localPipeline.sh",
            *(p.relative_to(ROOT).as_posix() for p in ROOT.glob("scripts/*.sh")),
        ]:
            text = read(rel)
            self.assertNotRegex(text, r"\bnpx\b", rel)
            self.assertNotRegex(text, r"\buvx\b", rel)

    def test_node_tools_are_pinned_and_locked(self):
        manifest = json.loads(read("tools/node/package.json"))
        lock = json.loads(read("tools/node/package-lock.json"))
        pins = manifest["devDependencies"]
        for name, version in pins.items():
            self.assertRegex(version, r"^\d+\.\d+\.\d+$", name)
            self.assertEqual(
                lock["packages"][f"node_modules/{name}"]["version"], version
            )
        self.assertEqual(lock["packages"][""]["devDependencies"], pins)
        for path, entry in lock["packages"].items():
            if path:
                self.assertTrue(entry.get("integrity", "").startswith("sha512-"), path)

    def test_python_tools_are_pinned_with_hashes(self):
        wanted = dict(
            re.findall(
                r"^([A-Za-z0-9_.-]+)==(\S+)$",
                read("tools/python/requirements.in"),
                re.MULTILINE,
            )
        )
        self.assertEqual(set(wanted), {"ruff", "black", "yamllint"})
        locked = read("tools/python/requirements.txt")
        for name, version in wanted.items():
            self.assertRegex(locked, rf"(?m)^{name}=={re.escape(version)} \\$")
        for block in re.split(r"\n(?=[A-Za-z0-9])", locked.split("\n", 1)[1]):
            if "==" in block:
                self.assertIn("--hash=sha256:", block)

    def test_the_dependency_page_names_the_locked_versions(self):
        page = read("docs/dependencies.md")
        manifest = json.loads(read("tools/node/package.json"))["devDependencies"]
        python = dict(
            re.findall(
                r"^(\w+)==(\S+)$", read("tools/python/requirements.in"), re.MULTILINE
            )
        )
        for name, version in {**manifest, **python}.items():
            short = name.rsplit("/", 1)[-1]
            self.assertRegex(
                page, rf"(?i)\| \[?{re.escape(short)}.*\| {re.escape(version)} \|", name
            )

    def test_sbom_validators_are_pinned_with_hashes(self):
        wanted = dict(
            re.findall(
                r"^([A-Za-z0-9_.-]+)(?:\[[a-z-]+\])?==(\S+)$",
                read("tools/sbom/requirements.in"),
                re.MULTILINE,
            )
        )
        self.assertEqual(
            set(wanted), {"cyclonedx-python-lib", "license-expression", "spdx-tools"}
        )
        locked = read("tools/sbom/requirements.txt")
        page = read("docs/dependencies.md")
        for name, version in wanted.items():
            self.assertRegex(locked, rf"(?m)^{name}=={re.escape(version)} \\$")
            self.assertRegex(page, rf"\| {re.escape(name)} \| {re.escape(version)} \|")
        for block in re.split(r"\n(?=[A-Za-z0-9])", locked.split("\n", 1)[1]):
            if "==" in block:
                self.assertIn("--hash=sha256:", block)

    def test_ci_tool_caches_follow_the_lock_files(self):
        ci = read(".github/workflows/ci.yml")
        keys = re.findall(r"key: tools-.*", ci)
        self.assertTrue(keys)
        for key in keys:
            self.assertIn("'tools/**'", key)


class LockedAdvisories(unittest.TestCase):
    def test_no_katex_with_a_known_advisory(self):
        # GHSA-238p-pmpm-9mq7: fixed after 0.18.1.
        lock = json.loads(read("tools/node/package-lock.json"))
        locked = {
            path: entry["version"]
            for path, entry in lock["packages"].items()
            if path.endswith("node_modules/katex")
        }
        self.assertTrue(locked)
        for path, version in locked.items():
            with self.subTest(path=path):
                self.assertGreater(
                    tuple(int(part) for part in version.split(".")), (0, 18, 1)
                )


class Workflows(unittest.TestCase):
    def test_ci_does_not_run_twice_for_a_tag(self):
        self.assertRegex(
            read(".github/workflows/ci.yml"), r'push:\n    branches: \["\*\*"\]'
        )

    def test_release_and_rehearsal_share_their_steps(self):
        ci = read(".github/workflows/ci.yml")
        release = read(".github/workflows/release.yml")
        for text in (ci, release):
            self.assertIn("scripts/release_build.sh", text)
            self.assertIn("scripts/release_assets.sh", text)
            self.assertNotIn("cargo cyclonedx", text)
            self.assertNotIn("sha256sum", text)
        self.assertIn("refs/heads/rc/", ci)

    def test_every_job_that_makes_release_assets_installs_uv(self):
        # release_assets.sh installs the SBOM validators with uv.
        for rel in (".github/workflows/ci.yml", ".github/workflows/release.yml"):
            jobs = re.split(r"\n  (?=[a-z][a-z-]*:\n)", read(rel))
            assets = [job for job in jobs if "scripts/release_assets.sh" in job]
            self.assertTrue(assets, rel)
            for job in assets:
                with self.subTest(workflow=rel, job=job.split(":", 1)[0]):
                    self.assertRegex(
                        job,
                        r"uses: astral-sh/setup-uv@[0-9a-f]{40}  # v[\d.]+\n +with:\n"
                        r' +version: "0.14.0"',
                    )

    def test_every_action_is_pinned_by_a_commit_sha(self):
        # WISH-031: a tag can be moved, a commit SHA cannot. The comment
        # names the release the SHA belongs to.
        for rel in (".github/workflows/ci.yml", ".github/workflows/release.yml"):
            uses = re.findall(r"uses: (\S+)(.*)", read(rel))
            self.assertTrue(uses, rel)
            for action, rest in uses:
                if action.startswith("./"):
                    continue
                with self.subTest(workflow=rel, action=action):
                    self.assertRegex(action, r"^[\w.-]+/[\w.-]+@[0-9a-f]{40}$")
                    self.assertRegex(rest, r"^  # v\d+\.\d+\.\d+$")

    def test_release_assets_make_and_check_both_sboms(self):
        script = read("scripts/release_assets.sh")
        for needle in (
            'sbom="dist/rust_and_robbery-${label}-${target}-sbom"',
            '"$sbom.cdx.json"',
            '"$sbom.spdx.json"',
            "scripts/sbom.py complete",
            "scripts/sbom.py spdx",
            "scripts/sbom.py check",
            "scripts/sbom_validate.py",
            "tools/sbom/requirements.txt",
            "--require-hashes",
            # Build-time crates are not built into the program (finding #4).
            "--no-build-deps",
            # The crates the program links, to compare with (finding #3).
            '--filter-platform "$target"',
            'scripts/sbom.py check --root "$root" --metadata',
        ):
            self.assertIn(needle, script)
        # Every file in dist/ is summed, so no second loop over the SBOMs.
        self.assertNotIn("SHA256SUMS.txt lacks", script)

    def test_the_tools_stage_installs_the_sbom_validators(self):
        # The python stage runs their tests; release_assets.sh reuses the
        # same folder and marker.
        pipeline = read("localPipeline.sh")
        tools = re.search(r"(?ms)^stage_tools\(\) \{\n.*?^\}\n", pipeline).group(0)
        self.assertIn(
            'install_python_lock "$ROOT/tools/sbom/requirements.txt" "$TOOLS_DIR/sbom"',
            tools,
        )
        assets = read("scripts/release_assets.sh")
        self.assertIn('validators="$root/target/tools/sbom"', assets)
        self.assertIn('"$validators/.installed-lock"', assets)

    def test_ci_requires_rendered_frames(self):
        ci = read(".github/workflows/ci.yml")
        e2e = ci.split("  e2e:", 1)[1].split("\n  windows:", 1)[0]
        self.assertIn('RR_E2E_RENDER: "1"', e2e)
        self.assertIn("if-no-files-found: error", e2e)

    def test_the_windows_job_stops_after_twice_its_usual_time(self):
        # Its debug test run takes about 45 minutes with the autoplay games; a
        # hung test stops after 90 instead of the six hours GitHub allows.
        ci = read(".github/workflows/ci.yml")
        windows = ci.split("\n  windows:", 1)[1].split("\n  coverage:", 1)[0]
        self.assertIn("    timeout-minutes: 90\n", windows)


class NodeToolInstall(unittest.TestCase):
    """install_node_tools with a fake npm and node: only the browser counts."""

    def install(self, node_script, before=""):
        text = read("localPipeline.sh")
        functions = "".join(
            match.group(0)
            for name in ("browser_ready", "install_node_tools")
            if (match := re.search(rf"(?ms)^{name}\(\) \{{\n.*?^\}}\n", text))
        )
        with tempfile.TemporaryDirectory() as tmp:
            shell = f"""
                set -euo pipefail
                ROOT={ROOT} NODE_DIR={tmp}/node PUPPETEER_CACHE_DIR={tmp}/browsers
                shell_dir=$PUPPETEER_CACHE_DIR/chrome-headless-shell/linux-1/chrome-headless-shell-linux64
                npm() {{ mkdir -p "$NODE_DIR/node_modules/puppeteer"; }}
                put_browser() {{
                    mkdir -p "$shell_dir"
                    echo >"$shell_dir/chrome-headless-shell"
                    chmod +x "$shell_dir/chrome-headless-shell"
                }}
                node() {{ {node_script}; }}
                {functions}
                {before}
                install_node_tools
                echo installed
                install_node_tools
                [ ! -x "$shell_dir/chrome-headless-shell" ] || echo browser
            """
            return subprocess.run(
                ["bash", "-c", shell],
                capture_output=True,
                text=True,
                encoding="utf-8",
                check=False,
            )

    def test_an_emptied_browser_folder_is_cleared_and_filled_again(self):
        # What a trimmed CI cache leaves: the folder without the program. The
        # real installer refuses such a folder.
        done = self.install(
            'echo download; [ -d "$PUPPETEER_CACHE_DIR" ] || put_browser',
            before='mkdir -p "$shell_dir"',
        )
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(done.stdout.split(), ["download", "installed", "browser"])

    def test_a_marked_install_without_its_browser_is_done_again(self):
        done = self.install(
            "echo download; put_browser",
            before='mkdir -p "$NODE_DIR"; '
            'cp "$ROOT/tools/node/package-lock.json" "$NODE_DIR/.installed-lock"',
        )
        self.assertEqual(
            done.stdout.split(), ["download", "installed", "browser"], done.stderr
        )

    def test_a_failed_download_stops_the_stage(self):
        # The installer of puppeteer ends with 0 also when it fails.
        done = self.install("true")
        self.assertNotEqual(done.returncode, 0)
        self.assertNotIn("installed", done.stdout)
        self.assertIn("browser of puppeteer is missing", done.stderr)


class PythonLockInstall(unittest.TestCase):
    """install_python_lock with a fake uv: a lock is installed once."""

    def test_a_lock_is_installed_once_and_again_when_it_changes(self):
        text = read("localPipeline.sh")
        function = re.search(r"(?ms)^install_python_lock\(\) \{\n.*?^\}\n", text).group(
            0
        )
        with tempfile.TemporaryDirectory() as tmp:
            shell = f"""
                set -euo pipefail
                uv() {{ echo "uv $1"; mkdir -p {tmp}/env/bin; }}
                {function}
                echo 'a==1' >{tmp}/lock.txt
                install_python_lock {tmp}/lock.txt {tmp}/env
                install_python_lock {tmp}/lock.txt {tmp}/env
                echo 'a==2' >{tmp}/lock.txt
                install_python_lock {tmp}/lock.txt {tmp}/env
                cat {tmp}/env/.installed-lock
            """
            done = subprocess.run(
                ["bash", "-c", shell],
                capture_output=True,
                text=True,
                encoding="utf-8",
                check=False,
            )
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(
            done.stdout.split("\n"),
            ["uv venv", "uv pip", "uv venv", "uv pip", "a==2", ""],
        )


class RenderSwitch(unittest.TestCase):
    """RR_E2E_RENDER: unset renders when it can, 0 never, 1 always or fails."""

    def e2e(self, value):
        with tempfile.TemporaryDirectory() as tmp:
            # A PATH with only the tools the script needs before the stage
            # starts: no cargo, no xvfb-run.
            for tool in ("dirname", "mkdir"):
                os.symlink(f"/usr/bin/{tool}", Path(tmp) / tool)
            env = {"PATH": tmp, "RR_E2E_RENDER": value, "HOME": tmp}
            done = subprocess.run(
                ["/usr/bin/bash", str(ROOT / "localPipeline.sh"), "e2e"],
                env=env,
                capture_output=True,
                text=True,
                encoding="utf-8",
                check=False,
            )
            return done.returncode, done.stdout + done.stderr

    def test_required_rendering_fails_without_a_display(self):
        code, out = self.e2e("1")
        self.assertEqual(code, 1)
        self.assertIn("e2e: RR_E2E_RENDER=1 needs a display or xvfb-run", out)
        self.assertNotIn("cargo", out)

    def test_an_unknown_value_fails(self):
        code, out = self.e2e("yes")
        self.assertEqual(code, 1)
        self.assertIn("e2e: RR_E2E_RENDER must be unset, 0 or 1 (got yes)", out)


if __name__ == "__main__":
    unittest.main()
