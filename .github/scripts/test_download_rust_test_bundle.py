"""Exercise Rust bundle retries and resume with real curl transfers over loopback."""

import base64
from contextlib import chdir, redirect_stdout
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import importlib.util
import json
from io import StringIO
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from threading import Event, Thread
import time
import unittest
from unittest.mock import patch


SPEC = importlib.util.spec_from_file_location(
    "rust_test_bundle", Path(__file__).with_name("download-rust-test-bundle.py"))
bundle = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(bundle)

FIXTURE = Path(__file__).with_name("fixtures") / "rust-test-bundle.zip.base64"
ARCHIVE = base64.b64decode(FIXTURE.read_bytes())
DIGEST = hashlib.sha256(ARCHIVE).hexdigest()


class RustTestBundleDownloadTests(unittest.TestCase):
    def setUp(self):
        self.archive = Path(self.enterContext(TemporaryDirectory())) / "bundle.zip"
        self.enterContext(chdir(self.archive.parent))
        self.output = self.enterContext(redirect_stdout(StringIO()))
        self.enterContext(patch.object(bundle, "STALL_SECONDS", 1))
        # A missing stall option should fail this test without waiting 285 seconds.
        self.enterContext(patch.object(bundle, "OVERALL_SECONDS", 12))
        self.enterContext(patch.object(bundle, "RETRY_DELAY_SECONDS", 0))
        self.enterContext(patch.dict("os.environ", {"NO_PROXY": "127.0.0.1"}))
        self.attempts = []
        self.ranges = []
        self.release = Event()

    def url(self, respond):
        attempts = self.attempts
        ranges = self.ranges

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                attempts.append(self.path)
                ranges.append(self.headers.get("Range"))
                respond(self, len(attempts))

            def log_message(self, *_args):
                pass

        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        thread = Thread(target=server.serve_forever, kwargs={"poll_interval": 0.05}, daemon=True)
        thread.start()
        self.addCleanup(server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(server.shutdown)
        self.addCleanup(self.release.set)
        return f"http://127.0.0.1:{server.server_port}/artifact"

    def respond(self, handler, stall=False, supports_range=True, payload=ARCHIVE, cut_after=None):
        range_header = handler.headers.get("Range")
        if range_header and supports_range and range_header.startswith("bytes="):
            start = int(range_header[6:].split("-", 1)[0])
            if start >= len(payload):
                handler.send_response(416)
                handler.send_header("Content-Range", f"bytes */{len(payload)}")
                handler.send_header("Content-Length", "0")
                handler.end_headers()
                return
            remaining = payload[start:]
            handler.send_response(206)
            handler.send_header("Content-Range", f"bytes {start}-{len(payload) - 1}/{len(payload)}")
            handler.send_header("Content-Length", str(len(remaining)))
            handler.end_headers()
            body = remaining[:cut_after] if cut_after is not None else (
                remaining[:7] if stall else remaining)
            handler.wfile.write(body)
            handler.wfile.flush()
            if stall:
                self.release.wait(13)
            return
        handler.send_response(200)
        handler.send_header("Content-Length", str(len(payload)))
        handler.end_headers()
        body = payload[:cut_after] if cut_after is not None else (
            payload[:7] if stall else payload)
        handler.wfile.write(body)
        handler.wfile.flush()
        if stall:
            self.release.wait(13)

    def fetch(self, respond, expected_digest=None):
        bundle.download_archive(self.url(respond), "", self.archive,
                                bundle.Deadline(time.monotonic()),
                                expected_digest=expected_digest)

    def test_attempt_budget(self):
        # Keep the speed detector outside the test window, like a slow moving stream.
        self.enterContext(patch.object(bundle, "STALL_SECONDS", 10))
        self.enterContext(patch.object(bundle, "FIRST_ATTEMPT_SECONDS", 1, create=True))
        cases = json.loads(FIXTURE.with_name("rust-attempt-budget.json").read_text())
        for case in cases:
            self.attempts.clear()
            self.archive.unlink(missing_ok=True)
            self.fetch(lambda handler, attempt: self.respond(
                handler, stall=case["slowFirst"] and attempt == 1))
            self.assertEqual(len(self.attempts), case["attempts"])
            self.assertEqual(self.archive.read_bytes(), ARCHIVE)

    def test_partial_stall_resumes_and_completes(self):
        self.fetch(lambda handler, attempt: self.respond(handler, stall=(attempt == 1)))

        self.assertEqual(self.archive.read_bytes(), ARCHIVE)
        self.assertEqual(len(self.attempts), 2)
        self.assertEqual(self.ranges, [None, "bytes=7-"])
        log = self.output.getvalue()
        self.assertRegex(log, r"attempt 1: 7 bytes in [0-9.]+s")
        self.assertIn("Retrying Rust test artifact transfer after curl exit 28", log)
        self.assertRegex(log, rf"attempt 2: {len(ARCHIVE)} bytes in [0-9.]+s")

    def test_cut_connection_resumes_with_fresh_signed_url_each_attempt(self):
        signed_hits = []
        api_hits = 0

        def serve(handler, _request_count):
            nonlocal api_hits
            if handler.path == "/artifact":
                api_hits += 1
                handler.send_response(302)
                handler.send_header("Location", f"/signed-{api_hits}?sig=secret-sig-{api_hits}")
                handler.end_headers()
                return
            signed_hits.append((handler.path, handler.headers.get("Range")))
            if len(signed_hits) == 1:
                self.respond(handler, cut_after=7)
            elif len(signed_hits) == 2:
                self.respond(handler, cut_after=10)
            else:
                self.respond(handler)

        self.download(serve, token="secret-bearer-token")
        payload = Path("target/merge-queue-bundle/suite.tar.zst")
        self.assertEqual(payload.read_bytes(), b"saved test payload")
        self.assertEqual(api_hits, 3)
        self.assertEqual(signed_hits, [
            ("/signed-1?sig=secret-sig-1", None),
            ("/signed-2?sig=secret-sig-2", "bytes=7-"),
            ("/signed-3?sig=secret-sig-3", "bytes=17-"),
        ])
        log = self.output.getvalue()
        self.assertNotIn("secret-bearer-token", log)
        self.assertNotIn("secret-sig-", log)

    def test_server_ignoring_range_after_redirect_restarts_from_zero(self):
        signed_hits = []
        api_hits = 0

        def serve(handler, _request_count):
            nonlocal api_hits
            if handler.path == "/artifact":
                api_hits += 1
                handler.send_response(302)
                handler.send_header("Location", f"/signed-{api_hits}?sig=secret-sig-{api_hits}")
                handler.end_headers()
                return
            signed_hits.append((handler.path, handler.headers.get("Range")))
            if len(signed_hits) == 1:
                self.respond(handler, supports_range=False, cut_after=7)
            else:
                self.respond(handler, supports_range=False)

        self.download(serve)
        payload = Path("target/merge-queue-bundle/suite.tar.zst")
        self.assertEqual(payload.read_bytes(), b"saved test payload")
        self.assertEqual(api_hits, 3)
        self.assertEqual(signed_hits, [
            ("/signed-1?sig=secret-sig-1", None),
            ("/signed-2?sig=secret-sig-2", "bytes=7-"),
            ("/signed-3?sig=secret-sig-3", None),
        ])
        log = self.output.getvalue()
        self.assertIn("Restarting Rust test artifact transfer from byte 0 after range rejection", log)
        self.assertNotIn("secret-sig-", log)

    def test_complete_partial_file_succeeds_after_http_416(self):
        self.archive.write_bytes(ARCHIVE)
        self.fetch(lambda handler, _attempt: self.respond(handler),
                   expected_digest=f"sha256:{DIGEST}")

        self.assertEqual(self.archive.read_bytes(), ARCHIVE)
        self.assertEqual(len(self.attempts), 1)
        self.assertEqual(self.ranges, [f"bytes={len(ARCHIVE)}-"])
        self.assertIn("already complete after HTTP 416", self.output.getvalue())

    def test_complete_partial_file_succeeds_after_curl_exit_22_http_416(self):
        self.archive.write_bytes(ARCHIVE)
        error = subprocess.CalledProcessError(22, ["curl"], output="416")
        with patch.object(bundle, "transfer_attempt", side_effect=error):
            bundle.download_archive("http://127.0.0.1/artifact", "", self.archive,
                                    bundle.Deadline(time.monotonic()),
                                    expected_digest=f"sha256:{DIGEST}")

        self.assertEqual(self.archive.read_bytes(), ARCHIVE)
        self.assertIn("already complete after HTTP 416", self.output.getvalue())

    def test_corrupt_partial_file_on_416_restarts_from_zero(self):
        self.archive.write_bytes(ARCHIVE + b"corrupt-tail")
        self.fetch(lambda handler, _attempt: self.respond(handler),
                   expected_digest=f"sha256:{DIGEST}")

        self.assertEqual(self.archive.read_bytes(), ARCHIVE)
        self.assertEqual(len(self.attempts), 2)
        self.assertEqual(self.ranges, [f"bytes={len(ARCHIVE) + 12}-", None])
        self.assertIn("Restarting Rust test artifact transfer from byte 0 after HTTP 416",
                      self.output.getvalue())

    def test_overall_deadline_is_fatal(self):
        with patch.object(bundle, "OVERALL_SECONDS", 2), patch.object(bundle, "STALL_SECONDS", 10):
            with self.assertRaises(subprocess.TimeoutExpired):
                self.download(lambda handler, _attempt: self.respond(handler, stall=True))

        self.assertEqual(len(self.attempts), 1)
        self.assertRegex(self.output.getvalue(), r"attempt 1: 7 bytes in [0-9.]+s")
        self.assertFalse(self.temporary_archive.parent.exists())
        self.assertNotIn("Retrying", self.output.getvalue())

    def test_missing_artifact_is_not_retried(self):
        with self.assertRaises(subprocess.CalledProcessError) as failure:
            self.fetch(lambda handler, _attempt: handler.send_error(404))

        self.assertEqual(failure.exception.stdout, "404")
        self.assertEqual(len(self.attempts), 1)
        self.assertNotIn("Retrying", self.output.getvalue())

    def download(self, respond, digest=DIGEST, token="fixture"):
        self.enterContext(patch.dict("os.environ", {
            "ARTIFACT_ID": "123", "ARTIFACT_DIGEST": digest,
            "GH_TOKEN": token, "GITHUB_REPOSITORY": "fixture/repo",
        }))
        local = self.url(respond)
        transfer = bundle.download_archive

        def redirect(_url, config, archive, deadline, expected_digest=None):
            self.temporary_archive = archive
            transfer(local, config, archive, deadline, expected_digest=expected_digest)

        with patch.object(bundle, "download_archive", redirect):
            bundle.download()

    def coverage_results(self):
        cases = json.loads(FIXTURE.with_name("rust-coverage-transfers.json").read_text())
        results = []
        for case in cases:
            self.attempts.clear()
            with TemporaryDirectory() as directory, chdir(directory):
                results.append(self.coverage_case(case))
        return results

    def coverage_case(self, case):
        self.enterContext(patch.dict("os.environ", {"RUST_TEST_BUNDLE": "coverage"}))
        try:
            self.download(lambda handler, attempt: self.respond(
                handler, cut_after=7 if attempt <= case["cuts"] else None),
                DIGEST if case["validDigest"] else "0" * 64)
            outcome = "verified"
        except bundle.DownloadError as error:
            self.assertIn("SHA256 mismatch", str(error))
            outcome = "digest mismatch"
        files = sorted(str(path) for path in Path("target").rglob("suite.tar.zst"))
        return [outcome, len(self.attempts), files]

    def test_coverage_transfers(self):
        expected = FIXTURE.with_name("rust-coverage-transfers.snap").read_text()
        self.assertEqual(json.dumps(self.coverage_results(), indent=2) + "\n", expected)

    def test_verified_bundle_is_extracted(self):
        self.download(lambda handler, _: self.respond(handler, stall=False))
        payload = Path("target/merge-queue-bundle/suite.tar.zst")
        self.assertEqual(payload.read_bytes(), b"saved test payload")
        self.assertFalse(self.temporary_archive.parent.exists())

    def test_mismatch_prevents_extraction(self):
        with self.assertRaisesRegex(bundle.DownloadError, "SHA256 mismatch"):
            self.download(lambda handler, _: self.respond(handler, stall=False), "0" * 64)
        self.assertFalse(Path("target").exists())
        self.assertFalse(self.temporary_archive.parent.exists())

    def test_wrong_checksum_after_resume_prevents_extraction(self):
        with self.assertRaisesRegex(bundle.DownloadError, "SHA256 mismatch"):
            self.download(
                lambda handler, attempt: self.respond(handler, cut_after=7 if attempt == 1 else None),
                "0" * 64,
            )
        self.assertEqual(self.ranges, [None, "bytes=7-"])
        self.assertFalse(Path("target").exists())
        self.assertFalse(self.temporary_archive.parent.exists())

    def test_truncated_response_is_fatal(self):
        def truncate(handler, _attempt):
            handler.send_response(200)
            handler.send_header("Content-Length", str(len(ARCHIVE)))
            handler.end_headers()
            handler.wfile.write(ARCHIVE[:7])

        with patch.object(bundle, "OVERALL_SECONDS", 1), patch.object(bundle, "RETRY_DELAY_SECONDS", 1):
            with self.assertRaises(TimeoutError):
                self.download(truncate)
        self.assertIn("Retrying Rust test artifact transfer after curl exit 18", self.output.getvalue())
        self.assertFalse(self.temporary_archive.parent.exists())


class RateTests(unittest.TestCase):
    def simulate(self, rate, recover_after=None, cut=False):
        case = json.loads(FIXTURE.with_name("rust-bundle-rates.json").read_text())
        total = case["bytes"]
        self.rate = case[rate] if rate else 0
        self.now = self.size = 0
        self.starts = []

        def advance(seconds):
            self.now += seconds

        def curl(args, *, timeout, **kwargs):
            offset = self.size
            self.assertEqual("--continue-at" in args, offset > 0)
            self.starts.append((self.now, offset))
            recovered = recover_after is not None and len(self.starts) > recover_after
            speed = case["fast"] if recovered else self.rate
            limit = int(args[args.index("--max-time") + 1]) if "--max-time" in args else 1000
            if speed < int(args[args.index("--speed-limit") + 1]):
                limit = int(args[args.index("--speed-time") + 1])
            if cut and not recovered:
                limit = 15
            duration = min(limit, (total - offset) / speed if speed else limit)
            advance(min(duration, timeout))
            self.size += round(min(duration, timeout) * speed)
            if duration > timeout:
                raise subprocess.TimeoutExpired(args, timeout)
            headers = (f"HTTP/2 206\r\nContent-Range: bytes {offset}-{total-1}/{total}\r\n\r\n206"
                       if offset else "200")
            if self.size < total:
                raise subprocess.CalledProcessError(18 if cut else 28, args, output=headers)
            return subprocess.CompletedProcess(args, 0, stdout=headers)

        with (patch.object(bundle, "partial_bytes", lambda _: self.size),
              patch.object(subprocess, "run", curl),
              patch.object(time, "monotonic", lambda: self.now),
              patch.object(time, "sleep", advance), redirect_stdout(StringIO())):
            try:
                bundle.download_archive("url", "", Path("bundle.zip"), bundle.Deadline(0))
            except (subprocess.TimeoutExpired, TimeoutError):
                return "deadline"
            except subprocess.CalledProcessError as error:
                return f"curl {error.returncode} at {self.now}s"
            return "complete"

    def test_recovery_after_six_interrupted_transfers(self):
        self.assertEqual(self.simulate("slow", recover_after=6, cut=True), "complete")
        self.assertEqual(self.starts[6], (96, 24300000))
        self.assertLess(self.now, 285)

    def test_always_slow(self):
        for rate in ("slow", "moving", "queue"):
            with self.subTest(rate=rate):
                self.assertEqual(self.simulate(rate), "deadline")
                self.assertEqual(self.now, 285)
                self.assertEqual(len(self.starts), 4)
                self.assertEqual(self.size, self.rate * 282)

    def test_slow_then_fast(self):
        self.assertEqual(self.simulate("moving", recover_after=1), "complete")
        self.assertEqual(self.starts, [(0, 0), (16, 9000000)])

    def test_queue_recovers_after_three_slow_connections(self):
        self.assertEqual(self.simulate("queue", recover_after=3), "complete")
        self.assertEqual(self.starts[-1], (48, 85500000))
        self.assertLess(self.now, 285)

    def test_fast_transfer_keeps_one_connection(self):
        self.assertEqual(self.simulate("fast"), "complete")
        self.assertEqual(self.starts, [(0, 0)])

    def test_stalled_until_deadline(self):
        self.assertEqual(self.simulate(0), "deadline")
        self.assertEqual(self.now, 285)
        self.assertGreater(len(self.starts), 6)
        self.assertLess(len(self.starts), 18)
