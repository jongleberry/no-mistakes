"""Exercise Rust bundle retries with real curl transfers over loopback."""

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
        self.enterContext(patch.object(bundle, "OVERALL_SECONDS", 8))
        self.enterContext(patch.dict("os.environ", {"NO_PROXY": "127.0.0.1"}))
        self.attempts = []
        self.release = Event()

    def url(self, respond):
        attempts = self.attempts

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                attempts.append(self.path)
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

    def respond(self, handler, stall):
        handler.send_response(200)
        handler.send_header("Content-Length", str(len(ARCHIVE)))
        handler.end_headers()
        handler.wfile.write(ARCHIVE[:7] if stall else ARCHIVE)
        handler.wfile.flush()
        if stall:
            self.release.wait(9)

    def fetch(self, respond):
        bundle.download_archive(self.url(respond), "", self.archive,
                                bundle.Deadline(time.monotonic()))

    def test_attempt_budget(self):
        # Keep the speed detector outside the test window, like a slow moving stream.
        self.enterContext(patch.object(bundle, "STALL_SECONDS", 10))
        self.enterContext(patch.object(bundle, "FIRST_ATTEMPT_SECONDS", 1, create=True))
        cases = json.loads(FIXTURE.with_name("rust-attempt-budget.json").read_text())
        for case in cases:
            self.attempts.clear()
            self.fetch(lambda handler, attempt: self.respond(
                handler, stall=case["slowFirst"] and attempt == 1))
            self.assertEqual(len(self.attempts), case["attempts"])
            self.assertEqual(self.archive.read_bytes(), ARCHIVE)

    def test_partial_stall_restarts_and_completes(self):
        self.fetch(lambda handler, attempt: self.respond(handler, stall=(attempt == 1)))

        self.assertEqual(self.archive.read_bytes(), ARCHIVE)
        self.assertEqual(len(self.attempts), 2)
        log = self.output.getvalue()
        self.assertRegex(log, r"attempt 1/2: 7 bytes in [0-9.]+s")
        self.assertIn("Retrying Rust test artifact transfer after curl exit 28", log)
        self.assertRegex(log, rf"attempt 2/2: {len(ARCHIVE)} bytes in [0-9.]+s")

    def test_persistent_stall_fails_after_one_retry(self):
        with self.assertRaises(subprocess.CalledProcessError) as failure:
            self.fetch(lambda handler, _attempt: self.respond(handler, stall=True))

        self.assertEqual(failure.exception.returncode, 28)
        self.assertEqual(len(self.attempts), 2)
        self.assertRegex(self.output.getvalue(), r"attempt 2/2: 7 bytes in [0-9.]+s")

    def test_overall_deadline_is_fatal(self):
        with patch.object(bundle, "OVERALL_SECONDS", 2), patch.object(bundle, "STALL_SECONDS", 10):
            with self.assertRaises(subprocess.TimeoutExpired):
                self.download(lambda handler, _attempt: self.respond(handler, stall=True))

        self.assertEqual(len(self.attempts), 1)
        self.assertRegex(self.output.getvalue(), r"attempt 1/2: 7 bytes in [0-9.]+s")
        self.assertFalse(self.temporary_archive.parent.exists())
        self.assertNotIn("Retrying", self.output.getvalue())

    def test_missing_artifact_is_not_retried(self):
        with self.assertRaises(subprocess.CalledProcessError) as failure:
            self.fetch(lambda handler, _attempt: handler.send_error(404))

        self.assertEqual(failure.exception.stdout, "404")
        self.assertEqual(len(self.attempts), 1)
        self.assertNotIn("Retrying", self.output.getvalue())

    def download(self, respond, digest=DIGEST):
        self.enterContext(patch.dict("os.environ", {
            "ARTIFACT_ID": "123", "ARTIFACT_DIGEST": digest,
            "GH_TOKEN": "fixture", "GITHUB_REPOSITORY": "fixture/repo",
        }))
        local = self.url(respond)
        transfer = bundle.download_archive

        def redirect(_url, _config, archive, deadline):
            self.temporary_archive = archive
            transfer(local, "", archive, deadline)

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
                handler, stall=attempt <= case["stalls"]),
                DIGEST if case["validDigest"] else "0" * 64)
            outcome = "verified"
        except bundle.DownloadError as error:
            self.assertIn("SHA256 mismatch", str(error))
            outcome = "digest mismatch"
        except subprocess.CalledProcessError as error:
            self.assertEqual(error.returncode, 28)
            outcome = "stall"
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

    def test_truncated_response_is_fatal(self):
        def truncate(handler, _attempt):
            handler.send_response(200)
            handler.send_header("Content-Length", str(len(ARCHIVE)))
            handler.end_headers()
            handler.wfile.write(ARCHIVE[:7])

        with self.assertRaises(subprocess.CalledProcessError) as failure:
            self.download(truncate)
        self.assertEqual(failure.exception.returncode, 18)
        self.assertRegex(self.output.getvalue(), r"attempt 2/2: 7 bytes in [0-9.]+s")
        self.assertFalse(self.temporary_archive.parent.exists())
