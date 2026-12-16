import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import binding_plan  # noqa: E402
import nextest_run  # noqa: E402
import run_bindings  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


class Command(unittest.TestCase):
    def test_an_empty_selection_fails_and_the_lock_is_kept(self):
        cmd = nextest_run.command("/t/cargo-nextest", "default", ["-E", "binary(x)"])
        self.assertEqual(cmd[:3], ["/t/cargo-nextest", "nextest", "run"])
        self.assertIn("--no-tests=fail", cmd)
        self.assertNotIn("--no-tests=pass", cmd)
        self.assertEqual(cmd[-2:], ["-E", "binary(x)"])
        for flag in ("--locked", "--all-features"):
            self.assertIn(flag, cmd)

    def test_no_task_or_config_passes_an_empty_selection(self):
        for path in [*(ROOT / "taskfiles").glob("*.yml"), ROOT / "taskfile.yml", ROOT / ".config/nextest.toml"]:
            self.assertNotIn("no-tests=pass", path.read_text(), path.name)


class Report(unittest.TestCase):
    def test_the_profile_report_is_copied_under_the_label(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "target/nextest/integration/junit/integration.xml"
            source.parent.mkdir(parents=True)
            source.write_text("<testsuites/>")
            dest = nextest_run.copy_report(root, "integration-ocx", "integration")
            self.assertEqual(dest, root / "target/reports/junit/integration-ocx.xml")
            self.assertEqual(dest.read_text(), "<testsuites/>")

    def test_no_report_means_none(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertIsNone(nextest_run.copy_report(Path(tmp), "unit", "default"))

    def test_every_profile_names_its_report_after_itself(self):
        config = tomllib.loads((ROOT / ".config/nextest.toml").read_text())
        for name, profile in config["profile"].items():
            self.assertEqual(profile["junit"]["path"], f"junit/{name}.xml", name)


class Bindings(unittest.TestCase):
    def test_the_real_plan_has_one_accepted_binding(self):
        plan = dict(binding_plan.plan())
        self.assertEqual(plan.get("ocx"), "accept")
        self.assertEqual(plan.get("ocx-previous"), "refuse")

    def test_core_version_is_the_x_y_z_of_the_tag(self):
        self.assertEqual(binding_plan.core_version("ocx.sh/ocx/cli:0.7.0-canary_20261214191621"), "0.7.0")
        self.assertEqual(binding_plan.core_version("ocx.sh/ocx/cli:0.6.8_20261115222333"), "0.6.8")
        with self.assertRaises(ValueError):
            binding_plan.core_version("ocx.sh/ocx/cli:latest")

    def test_an_accepted_run_pins_the_binary_and_leads_path_with_it(self):
        env = run_bindings.environment({"PATH": "/usr/bin", "OCX_BINARY_PIN": "/outer/ocx"}, "/b/bin/ocx", "accept", "0.7.0")
        self.assertEqual(env["OCX_BINARY_PIN"], "/b/bin/ocx")
        self.assertTrue(env["PATH"].startswith("/b/bin"))
        self.assertEqual((env["OCX_SDK_TEST_EXPECT"], env["OCX_SDK_TEST_CORE"], env["OCX_SDK_TEST_BINARY"]), ("accept", "0.7.0", "/b/bin/ocx"))

    def test_a_refused_run_leaves_path_and_pin_alone(self):
        env = run_bindings.environment({"PATH": "/usr/bin"}, "/b/bin/ocx", "refuse", "0.7.0")
        self.assertEqual(env["PATH"], "/usr/bin")
        self.assertNotIn("OCX_BINARY_PIN", env)

    def test_the_filters(self):
        self.assertEqual(run_bindings.filterset("refuse", False), "binary(integration)")
        self.assertIn("binary(docs)", run_bindings.filterset("accept", False))
        free = run_bindings.filterset("accept", True)
        self.assertIn("roundtrip", free)
        self.assertIn("child", free)
        self.assertNotIn("binary(docs)", free)


if __name__ == "__main__":
    unittest.main()
