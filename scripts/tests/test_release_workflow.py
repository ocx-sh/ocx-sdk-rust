import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = (ROOT / ".github/workflows/release.yml").read_text()
ACTION = "rust-lang/crates-io-auth-action"


def top(key: str) -> str:
    """Body of a top-level key: the lines up to the next top-level key."""
    match = re.search(rf"^{key}:(.*?)(?=^\S|\Z)", WORKFLOW, re.M | re.S)
    assert match, f"no top-level {key}"
    return match.group(0)


def job(name: str) -> str:
    match = re.search(rf"^  {name}:\n(.*?)(?=^  \S|\Z)", top("jobs"), re.M | re.S)
    assert match, f"no job {name}"
    return match.group(0)


class ReleaseWorkflow(unittest.TestCase):
    def test_dispatch_is_the_only_trigger(self):
        self.assertRegex(top("on"), r"^on:\s*\n\s+workflow_dispatch:", )
        self.assertEqual(re.findall(r"^  ([a-z_]+):", top("on"), re.M), ["workflow_dispatch"])

    def test_root_permissions_are_empty(self):
        self.assertRegex(WORKFLOW, re.compile(r"^permissions: \{\}$", re.M))

    def test_only_the_publish_job_holds_id_token(self):
        self.assertEqual(WORKFLOW.count("id-token: write"), 1)
        self.assertIn("id-token: write", job("publish"))

    def test_publish_job_uses_the_crates_io_environment(self):
        self.assertRegex(job("publish"), r"environment:\s*\n?\s*(name: )?crates-io\b")

    def test_every_job_has_permissions_and_timeout(self):
        for name in re.findall(r"^  ([a-z-]+):$", top("jobs"), re.M):
            body = job(name)
            self.assertIn("permissions:", body, name)
            self.assertRegex(body, r"timeout-minutes: \d+", name)

    def test_auth_action_is_pinned_to_a_sha(self):
        self.assertRegex(WORKFLOW, rf"uses: {ACTION}@[0-9a-f]{{40}} # v\d+\.\d+\.\d+")

    def test_every_remote_use_is_sha_pinned(self):
        for line in re.findall(r"uses: (\S+)", WORKFLOW):
            self.assertRegex(line, r"@[0-9a-f]{40}$", line)

    def test_checkout_drops_credentials(self):
        self.assertEqual(WORKFLOW.count("actions/checkout@"), WORKFLOW.count("persist-credentials: false"))

    def test_concurrency_does_not_cancel(self):
        self.assertRegex(top("concurrency"), r"cancel-in-progress: false")

    def test_jobs_run_only_on_main(self):
        for name in ("verify", "publish"):
            self.assertIn("github.ref == 'refs/heads/main'", job(name), name)

    def test_publish_runs_after_verify_and_calls_a_task(self):
        body = job("publish")
        self.assertRegex(body, r"needs: \[?verify\]?")
        self.assertIn("task release:publish", body)

    def test_inputs_are_a_required_version_and_a_boolean_dry_run_that_defaults_to_true(self):
        inputs = top("on")
        self.assertRegex(inputs, r"version:\n(?:\s+\w+: .*\n)*?\s+required: true\n(?:\s+\w+: .*\n)*?\s+type: string")
        self.assertRegex(inputs, r"dry_run:\n(?:\s+\w+: .*\n)*?\s+type: boolean\n\s+default: true")

    def test_publish_is_skipped_on_a_dry_run(self):
        self.assertRegex(job("publish"), r"if: .*&& !inputs\.dry_run")

    def test_verify_checks_the_version_and_the_tag_before_the_gate_and_without_publishing(self):
        body = job("verify")
        self.assertLess(body.index("task release:validate"), body.index("task release:verify"))
        self.assertIn("refs/tags/v$VERSION^{commit}", body)
        self.assertIn("github.sha", body)
        self.assertIn("fetch-depth: 0", body)
        self.assertNotIn("release:publish", body)

    def test_inputs_reach_shell_only_through_env(self):
        for line in WORKFLOW.splitlines():
            if "inputs." in line and not line.lstrip().startswith(("#", "description:")):
                self.assertTrue(
                    re.match(r"\s+(VERSION|SHA): \$\{\{ (inputs\.version|github\.sha) \}\}$", line) or line.lstrip().startswith("if:"),
                    line,
                )
        for body in re.findall(r"run: \|\n((?:\s{10}.*\n)+)", WORKFLOW):
            self.assertNotIn("${{", body)

    def test_the_publish_task_builds_nothing_because_the_verify_job_rehearsed_the_same_commit(self):
        taskfile = (ROOT / "taskfiles/release.taskfile.yml").read_text()
        publish = re.search(r"^  publish:\n(.*?)(?=^  \S|\Z)", taskfile, re.M | re.S)
        assert publish, "no release:publish task"
        self.assertRegex(publish.group(1), re.compile(r"^\s+- cargo publish --locked --no-verify$", re.M))
        self.assertIn("task release:verify", job("verify"))
        self.assertIn("cargo publish --dry-run --locked", re.search(r"^  dry-run:\n(.*?)(?=^  \S|\Z)", taskfile, re.M | re.S).group(1))

    def test_no_stored_registry_token(self):
        self.assertNotRegex(WORKFLOW, r"secrets\.[A-Z_]*(CARGO|CRATES)")


if __name__ == "__main__":
    unittest.main()
