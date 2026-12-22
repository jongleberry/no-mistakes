"""Regression tests for progress-based timeouts, resume, and range recovery."""
from contextlib import redirect_stderr
import io
import json
from pathlib import Path
import subprocess
from unittest.mock import patch


class RetryTimeoutTestMixin:
    def test_retry_after_drop_preserves_linux_component_partial_bytes(self):
        download = self.download
        self.metadata = json.loads((self.fixtures / "linux-metadata.json").read_text())
        addon_attempts = {"count": 0}

        def transport(argv, **kwargs):
            if "--output" in argv and argv[-1].endswith("/125/zip"):
                self.calls.append((argv, kwargs))
                archive = Path(argv[argv.index("--output") + 1])
                addon_attempts["count"] += 1
                if addon_attempts["count"] == 1:
                    archive.write_bytes(b"partial-addon")
                    raise subprocess.CalledProcessError(18, argv)
                self.assertEqual(archive.read_bytes(), b"partial-addon")
                self.assertIn("--continue-at", argv)
            return self.transport(argv, **kwargs)

        with (
            self.patch_curl(transport),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, errors = self.run_main(["linux-runtime-cli", "linux-runtime-addon"])
        self.assertEqual(code, 0, errors)
        self.assertTrue(report["success"])
        self.assertEqual(addon_attempts["count"], 2)
        sleep.assert_called_once_with(1)
        self.assertIn("retrying linux-runtime-addon", errors)

    def test_repeated_stalls_fail_with_diagnostics(self):
        download = self.download
        self.metadata = json.loads((self.fixtures / "linux-metadata.json").read_text())

        def transfer(command, config, archive, deadline, *_):
            if command[-1].endswith("/125/zip"):
                archive.write_bytes(b"partial-addon")
                raise download.StallTimeoutError("no new bytes for 15 seconds after 13 bytes")
            deadline.remaining()
            return self.transport(command, input=config, text=True, stdout=subprocess.PIPE)

        with (
            patch.object(download.subprocess, "run", side_effect=self.transport),
            patch.object(download, "run_transfer_process", side_effect=transfer),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, errors = self.run_main(["linux-runtime-cli", "linux-runtime-addon"])
        self.assertEqual(code, 1)
        self.assertFalse(report["success"])
        self.assertEqual(report["failed"], {
            "name": "linux-runtime-addon", "stage": "download", "attempts": 3, "bytes": 13})
        self.assertIn("linux-runtime-addon", errors)
        self.assertIn("StallTimeoutError", errors)
        self.assertIn("no new bytes", errors)
        self.assertEqual([entry.args for entry in sleep.call_args_list], [(1,), (2,)])
        self.assertFalse(Path("target/debug/no-mistakes.node").exists())

    def test_http_416_with_complete_bytes_uses_verified_archive(self):
        download = self.download
        attempts = {"count": 0}

        def transport(argv, **kwargs):
            if "--output" in argv:
                attempts["count"] += 1
                if attempts["count"] == 1:
                    result = self.transport(argv, **kwargs)
                    raise subprocess.CalledProcessError(18, argv, output=result.stdout)
                self.assertEqual(attempts["count"], 2)
                raise subprocess.CalledProcessError(22, argv, output="416")
            return self.transport(argv, **kwargs)

        with (
            self.patch_curl(transport),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, errors = self.run_main()
        self.assertEqual(code, 0)
        self.assertTrue(report["success"])
        self.assertEqual(attempts["count"], 2)
        self.assertIn("using complete native-runtime-test-target", errors)
        self.assertNotIn("restarting from byte 0", errors)
        sleep.assert_called_once_with(1)
        self.assertEqual(Path("target/debug/no-mistakes.exe").read_bytes(),
                         b"native runtime fixture\n")

    def test_http_416_preserves_partial_bytes_and_downloads_fresh(self):
        download = self.download
        statuses = iter(json.loads(
            (self.fixtures / "http-transfer-statuses.json").read_text()
        )["range_not_satisfiable"])
        attempts = {"count": 0}
        preserved_seen = []

        def transport(argv, **kwargs):
            if "--output" in argv:
                attempts["count"] += 1
                archive = Path(argv[argv.index("--output") + 1])
                if attempts["count"] == 1:
                    archive.write_bytes(b"full-but-stalled")
                    raise subprocess.CalledProcessError(18, argv)
                status = next(statuses)
                if status != "200":
                    raise subprocess.CalledProcessError(22, argv, output=status)
                preserved = archive.with_name(archive.name + ".partial")
                preserved_seen.append(preserved.is_file() and preserved.read_bytes() == b"full-but-stalled")
                self.assertFalse(archive.exists())
                self.assertNotIn("--continue-at", argv)
            return self.transport(argv, **kwargs)

        with (
            self.patch_curl(transport),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, errors = self.run_main()
        self.assertEqual(code, 0)
        self.assertTrue(report["success"])
        self.assertEqual(preserved_seen, [True])
        self.assertIn("cannot resume native-runtime-test-target", errors)
        self.assertIn("rejected HTTP range requests", errors)
        sleep.assert_called_once_with(1)
        self.assertEqual(Path("target/debug/no-mistakes.exe").read_bytes(),
                         b"native runtime fixture\n")

    def test_http_416_without_partial_bytes_fails_closed(self):
        download = self.download
        with (
            self.patch_curl(self.http_transport("range_not_satisfiable")),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, _ = self.run_main()
        self.assertEqual(code, 1)
        self.assertFalse(report["success"])
        self.assertEqual(len(self.calls), 2)
        sleep.assert_not_called()

    def fake_popen(self, behavior, on_kill=None, prepare=None):
        processes = []

        class Process:
            def __init__(self, argv, index):
                self.argv = argv
                self.index = index
                self.archive = Path(argv[argv.index("--output") + 1])
                self.stdin = io.StringIO()
                self.stdout = io.StringIO("200")
                self.returncode = None
                self.poll_count = 0
                self.killed = False

            def poll(self):
                if self.returncode is not None:
                    return self.returncode
                self.poll_count += 1
                result = behavior(self)
                if result is not None:
                    self.returncode = result
                return self.returncode

            def kill(self):
                self.killed = True
                if self.returncode is None:
                    self.returncode = -9
                if on_kill is not None:
                    on_kill(self)

            def wait(self):
                if self.returncode is None:
                    self.returncode = 0
                return self.returncode

        def factory(argv, **_kwargs):
            process = Process(argv, len(processes))
            if prepare:
                prepare(process)
            processes.append(process)
            return process

        return processes, factory

    def respond(self, process, status, content_range):
        self.assertEqual(process.argv[process.argv.index("--dump-header") + 1], "-")
        process.stdout = io.StringIO(
            "HTTP/2 302 Found\r\n\r\n"
            f"HTTP/2 {status}\r\nContent-Range: {content_range}\r\n\r\n{status[:3]}"
        )

    def test_throughput_and_resume(self):
        download = self.download
        cases = json.loads((self.fixtures / "throughput.json").read_text())
        for case in cases:
            with self.subTest(case=case):
                archive = Path(case["name"] + ".zip")
                now = [0.0]

                def behavior(process):
                    if process.index == 0:
                        chunks = case["chunks"]
                        if process.poll_count <= len(chunks):
                            with archive.open("ab") as output:
                                output.write(b"x" * chunks[process.poll_count - 1])
                            return None
                        self.assertEqual(archive.stat().st_size, 300)
                    elif process.index == 1:
                        offset = archive.stat().st_size
                        self.assertLess(offset, 10)
                        with archive.open("ab") as output:
                            output.write(b"x" * (300 - offset) if case["attempts"] == 2 else b"bad")
                    else:
                        self.assertFalse(archive.exists())
                        archive.write_bytes(b"x" * 300)
                    return 0

                def prepare(process):
                    if process.index == 1:
                        self.respond(process, case["status"], case["range"].format(archive.stat().st_size))

                processes, factory = self.fake_popen(behavior, prepare=prepare)
                with (
                    patch.object(download.subprocess, "Popen", side_effect=factory),
                    patch.object(download.time, "monotonic", side_effect=lambda: now[0]),
                    patch.object(download.time, "sleep",
                                 side_effect=lambda seconds: now.__setitem__(0, now[0] + (5 if seconds < 1 else seconds))),
                    redirect_stderr(io.StringIO()),
                ):
                    download.download("owner/repo", {"id": 1, "size_in_bytes": 300,
                                      "digest": "sha256:" + "0" * 64}, "", archive, download.Deadline())
                self.assertEqual(len(processes), case["attempts"])
                self.assertEqual(archive.read_bytes(), b"x" * 300)

    def test_slow_download_with_continued_progress_survives_old_attempt_budget(self):
        download = self.download
        archive = Path("slow-runtime.zip")
        now = [0.0]

        def behavior(process):
            if process.poll_count <= 12:
                with process.archive.open("ab") as output:
                    output.write(b"x" * 1024)
                return None
            return 0

        processes, factory = self.fake_popen(behavior)
        with (
            patch.object(download.subprocess, "run",
                         side_effect=AssertionError("download must not use subprocess.run")),
            patch.object(download.subprocess, "Popen", side_effect=factory),
            patch.object(download.time, "monotonic", side_effect=lambda: now[0]),
            patch.object(download.time, "sleep", side_effect=lambda _seconds: now.__setitem__(0, now[0] + 10)),
        ):
            deadline = download.Deadline()
            download.transfer("https://example.invalid/runtime.zip", archive, "", deadline, resume=True)
        self.assertGreater(now[0], download.OVERALL_SECONDS / download.DOWNLOAD_ATTEMPTS)
        self.assertEqual(len(processes), 1)
        self.assertEqual(archive.read_bytes(), b"x" * (12 * 1024))

    def test_stalled_download_fails_fast_when_no_new_bytes_arrive(self):
        download = self.download
        archive = Path("stalled-runtime.zip")
        now = [0.0]
        kills = []

        def behavior(_process):
            return None

        processes, factory = self.fake_popen(behavior, on_kill=lambda process: kills.append(now[0]))
        with (
            patch.object(download.subprocess, "run",
                         side_effect=AssertionError("download must not use subprocess.run")),
            patch.object(download.subprocess, "Popen", side_effect=factory),
            patch.object(download.time, "monotonic", side_effect=lambda: now[0]),
            patch.object(download.time, "sleep",
                         side_effect=lambda seconds: now.__setitem__(0, now[0] + seconds)),
        ):
            deadline = download.Deadline()
            with redirect_stderr(io.StringIO()):
                with self.assertRaises(download.StallTimeoutError) as failure:
                    download.transfer("https://example.invalid/runtime.zip", archive, "", deadline, resume=True)
        self.assertIn("no new bytes", str(failure.exception))
        self.assertEqual(len(processes), download.DOWNLOAD_ATTEMPTS)
        self.assertTrue(all(process.killed for process in processes))
        self.assertLess(now[0], download.OVERALL_SECONDS / download.DOWNLOAD_ATTEMPTS)
        self.assertEqual(len(kills), download.DOWNLOAD_ATTEMPTS)

    def test_overall_deadline_still_stops_a_progressing_download(self):
        download = self.download
        archive = Path("deadline-runtime.zip")
        now = [0.0]

        def behavior(process):
            with process.archive.open("ab") as output:
                output.write(b"x")
            return None

        processes, factory = self.fake_popen(behavior)
        with (
            patch.object(download.subprocess, "run",
                         side_effect=AssertionError("download must not use subprocess.run")),
            patch.object(download.subprocess, "Popen", side_effect=factory),
            patch.object(download.time, "monotonic", side_effect=lambda: now[0]),
            patch.object(download.time, "sleep", side_effect=lambda _seconds: now.__setitem__(0, now[0] + 10)),
        ):
            deadline = download.Deadline()
            with self.assertRaises(TimeoutError) as failure:
                download.transfer("https://example.invalid/runtime.zip", archive, "", deadline, resume=True)
        self.assertIn(f"exceeded {download.OVERALL_SECONDS} seconds", str(failure.exception))
        self.assertEqual(len(processes), 1)
        self.assertTrue(processes[0].killed)
        self.assertGreater(archive.stat().st_size, 0)

    def test_retry_resumes_from_bytes_already_received(self):
        download = self.download
        archive = Path("resumed-runtime.zip")

        def behavior(process):
            if process.index == 0:
                process.archive.write_bytes(b"partial-")
                return 18
            self.assertEqual(process.archive.read_bytes(), b"partial-")
            with process.archive.open("ab") as output:
                output.write(b"rest")
            return 0

        def prepare(process):
            if process.index:
                self.respond(process, "206 Partial Content", "bytes 8-11/12")

        processes, factory = self.fake_popen(behavior, prepare=prepare)
        with (
            patch.object(download.subprocess, "run",
                         side_effect=AssertionError("download must not use subprocess.run")),
            patch.object(download.subprocess, "Popen", side_effect=factory),
            patch.object(download.time, "sleep"),
        ):
            with redirect_stderr(io.StringIO()):
                download.transfer("https://example.invalid/runtime.zip", archive, "",
                                  download.Deadline(), resume=True)
        self.assertEqual(len(processes), 2)
        self.assertIn("--continue-at", processes[1].argv)
        self.assertEqual(archive.read_bytes(), b"partial-rest")

    def test_fresh_retry_clears_partial_bytes_before_restart(self):
        download = self.download
        archive = Path("fresh-runtime.zip")

        def behavior(process):
            if process.index == 0:
                process.archive.write_bytes(b"x" * 4096)
                return 18
            self.assertFalse(process.archive.exists())
            process.archive.write_bytes(b"short")
            return 0

        processes, factory = self.fake_popen(behavior)
        with (
            patch.object(download.subprocess, "run",
                         side_effect=AssertionError("download must not use subprocess.run")),
            patch.object(download.subprocess, "Popen", side_effect=factory),
            patch.object(download.time, "sleep"),
        ):
            with redirect_stderr(io.StringIO()):
                download.transfer("https://example.invalid/runtime.zip", archive, "",
                                  download.Deadline(), resume=False)
        self.assertEqual(len(processes), 2)
        self.assertNotIn("--continue-at", processes[1].argv)
        self.assertEqual(archive.read_bytes(), b"short")

    def metadata_transport(self, exits, http_status=None):
        pending = list(exits)

        def transport(argv, **kwargs):
            if "--output" not in argv and pending:
                self.calls.append((argv, kwargs))
                code = pending.pop(0)
                if code:
                    status = http_status if code == 22 else None
                    raise subprocess.CalledProcessError(
                        code, argv, output=f"\n{status}" if status else None)
            return self.transport(argv, **kwargs)

        return transport

    def test_metadata_timeout_retries_then_succeeds(self):
        download = self.download
        with (
            self.patch_curl(self.metadata_transport([28])),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, errors = self.run_main()
        self.assertEqual(code, 0, errors)
        self.assertTrue(report["success"])
        self.assertEqual(len(self.calls), 3)
        self.assertEqual(self.calls[0][0], self.calls[1][0])
        sleep.assert_called_once_with(1)
        self.assertIn("retrying metadata (attempt 1/3 curl exit 28)", errors)

    def test_repeated_metadata_timeouts_report_attempts(self):
        download = self.download
        with (
            self.patch_curl(self.metadata_transport([28, 28, 28])),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, errors = self.run_main()
        self.assertEqual(code, 1)
        self.assertEqual(report["failed"], {
            "name": "native-runtime-test-target", "stage": "metadata", "attempts": 3, "bytes": 0})
        self.assertEqual([entry.args for entry in sleep.call_args_list], [(1,), (2,)])
        self.assertIn("failed during metadata", errors)

    def test_metadata_http_5xx_and_429_retry_then_succeed(self):
        download = self.download
        for status in (503, 429):
            with self.subTest(status=status):
                self.calls.clear()
                with (
                    self.patch_curl(self.metadata_transport([22], status)),
                    patch.object(download.time, "sleep") as sleep,
                ):
                    code, report, errors = self.run_main()
                self.assertEqual(code, 0, errors)
                self.assertTrue(report["success"])
                self.assertEqual(self.calls[0][0], self.calls[1][0])
                sleep.assert_called_once_with(1)
                self.assertIn(f"retrying metadata (attempt 1/3 curl exit 22 HTTP {status})", errors)

    def test_metadata_http_error_is_not_retried(self):
        download = self.download
        with (
            self.patch_curl(self.metadata_transport([22])),
            patch.object(download.time, "sleep") as sleep,
        ):
            code, report, _ = self.run_main()
        self.assertEqual(code, 1)
        self.assertEqual(report["failed"]["attempts"], 1)
        self.assertEqual(len(self.calls), 1)
        sleep.assert_not_called()
