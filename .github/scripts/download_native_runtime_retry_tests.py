"""Regression tests for bounded per-attempt timeouts and HTTP 416 resume recovery."""
import json
from pathlib import Path
import subprocess
from unittest.mock import patch


class RetryTimeoutTestMixin:
    def test_resumable_attempt_timeout_retries_and_preserves_partial_bytes(self):
        download = self.download
        self.metadata = json.loads((self.fixtures / "linux-metadata.json").read_text())
        now, addon_attempts = [0.0], {"count": 0}

        def transport(argv, **kwargs):
            if "--output" in argv and argv[-1].endswith("/125/zip"):
                self.calls.append((argv, kwargs))
                archive = Path(argv[argv.index("--output") + 1])
                addon_attempts["count"] += 1
                if addon_attempts["count"] == 1:
                    archive.write_bytes(b"partial-addon")
                    now[0] += kwargs["timeout"]
                    raise subprocess.TimeoutExpired(argv, kwargs["timeout"])
                self.assertEqual(archive.read_bytes(), b"partial-addon")
                self.assertIn("--continue-at", argv)
                self.calls.pop()
            return self.transport(argv, **kwargs)

        with (
            patch.object(download.time, "monotonic", side_effect=lambda: now[0]),
            patch.object(download.time, "sleep") as sleep,
            patch.object(download.subprocess, "run", side_effect=transport),
        ):
            code, report, errors = self.run_main(["linux-runtime-cli", "linux-runtime-addon"])
        self.assertEqual(code, 0, errors)
        self.assertTrue(report["success"])
        self.assertEqual(addon_attempts["count"], 2)
        addon_calls = [opt["timeout"] for argv, opt in self.calls
                       if "--output" in argv and argv[-1].endswith("/125/zip")]
        self.assertEqual(addon_calls, [100.0, 100.0])
        sleep.assert_called_once_with(1)
        self.assertIn("retrying linux-runtime-addon", errors)

    def test_repeated_attempt_timeouts_fail_with_diagnostics(self):
        download = self.download
        self.metadata = json.loads((self.fixtures / "linux-metadata.json").read_text())
        now = [0.0]

        def transport(argv, **kwargs):
            if "--output" in argv and argv[-1].endswith("/125/zip"):
                self.calls.append((argv, kwargs))
                Path(argv[argv.index("--output") + 1]).write_bytes(b"partial-addon")
                now[0] += kwargs["timeout"]
                raise subprocess.TimeoutExpired(argv, kwargs["timeout"])
            return self.transport(argv, **kwargs)

        with (
            patch.object(download.time, "monotonic", side_effect=lambda: now[0]),
            patch.object(download.time, "sleep",
                         side_effect=lambda s: now.__setitem__(0, now[0] + s)) as sleep,
            patch.object(download.subprocess, "run", side_effect=transport),
        ):
            code, report, errors = self.run_main(["linux-runtime-cli", "linux-runtime-addon"])
        self.assertEqual(code, 1)
        self.assertFalse(report["success"])
        self.assertEqual(report["failed"], {
            "name": "linux-runtime-addon", "stage": "download", "attempts": 3, "bytes": 13})
        self.assertIn("linux-runtime-addon", errors)
        self.assertIn("TimeoutExpired", errors)
        self.assertEqual([entry.args for entry in sleep.call_args_list], [(1,), (2,)])
        self.assertFalse(Path("target/debug/no-mistakes.node").exists())

    def test_http_416_after_partial_discards_and_downloads_fresh(self):
        download = self.download
        statuses = iter(json.loads(
            (self.fixtures / "http-transfer-statuses.json").read_text()
        )["range_not_satisfiable"])
        attempts = {"count": 0}

        def transport(argv, **kwargs):
            if "--output" in argv:
                attempts["count"] += 1
                archive = Path(argv[argv.index("--output") + 1])
                if attempts["count"] == 1:
                    self.calls.append((argv, kwargs))
                    archive.write_bytes(b"full-but-stalled")
                    raise subprocess.TimeoutExpired(argv, kwargs["timeout"])
                status = next(statuses)
                if status != "200":
                    self.calls.append((argv, kwargs))
                    raise subprocess.CalledProcessError(22, argv, output=status)
                self.assertFalse(archive.exists())
                self.assertNotIn("--continue-at", argv)
            return self.transport(argv, **kwargs)

        with (
            patch.object(download.subprocess, "run", side_effect=transport),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, errors = self.run_main()
        self.assertEqual(code, 0)
        self.assertTrue(report["success"])
        self.assertIn("restarting native-runtime-test-target from byte 0", errors)
        sleep.assert_called_once_with(1)
        self.assertEqual(Path("target/debug/no-mistakes.exe").read_bytes(),
                         b"native runtime fixture\n")

    def test_http_416_without_partial_bytes_fails_closed(self):
        download = self.download
        with (
            patch.object(download.subprocess, "run",
                         side_effect=self.http_transport("range_not_satisfiable")),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, _ = self.run_main()
        self.assertEqual(code, 1)
        self.assertFalse(report["success"])
        self.assertEqual(len(self.calls), 2)
        sleep.assert_not_called()
