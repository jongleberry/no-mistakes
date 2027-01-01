"""Fetch the exact artifact uploaded by a Rust test or coverage build job."""

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time

from native_runtime_archive import (
    DownloadError, HTTP_ERROR, RANGE_UNSUPPORTED, content_range_total, extract,
    is_range_rejection, partial_bytes, split_response_headers, validate_resume, verify,
)

# Leave time for verification and failure diagnostics within the five-minute step.
OVERALL_SECONDS = 285
FIRST_ATTEMPT_SECONDS = 120
SPEED_RETRIES = 3
MAX_RETRY_DELAY_SECONDS = 15
RETRY_DELAY_SECONDS = 1
STALL_SECONDS = 15
# An 852 MB queue bundle needs about 3 MB/s to finish in 285 seconds.
MIN_BYTES_PER_SECOND = 3_000_000
TRANSIENT_CURL_EXITS = {6, 7, 18, 28, 35, 52, 55, 56}


class Deadline:
    def __init__(self, started):
        self.end = started + OVERALL_SECONDS

    def remaining(self):
        seconds = self.end - time.monotonic()
        if seconds <= 0:
            raise TimeoutError(f"Rust test bundle download exceeded {OVERALL_SECONDS} seconds")
        return seconds


def transfer_attempt(url, config, archive, deadline, attempt, resume=True):
    if not resume:
        archive.unlink(missing_ok=True)
    offset = partial_bytes(archive)
    resuming = resume and offset > 0
    # Reconnects can share the same slow route. After three tries, keep a
    # moving stream and let curl interrupt only a complete stall.
    limit = ["--max-time", str(FIRST_ATTEMPT_SECONDS)] if attempt <= SPEED_RETRIES else []
    minimum = MIN_BYTES_PER_SECOND if attempt <= SPEED_RETRIES else 1
    extra = ["--continue-at", "-", "--dump-header", "-"] if resuming else []
    timeout = deadline.remaining()
    started = time.monotonic()
    try:
        result = subprocess.run(
            ["curl", "--disable", "--config", "-", "--fail", "--location",
             "--silent", "--show-error", "--connect-timeout", "10", "--no-buffer", *limit,
             "--speed-limit", str(minimum), "--speed-time", str(STALL_SECONDS),
             *extra, "--write-out", "%{http_code}", "--output", str(archive), url],
            input=config, stdout=subprocess.PIPE, text=True, encoding="latin-1",
            check=True, timeout=timeout,
        )
    except subprocess.CalledProcessError as error:
        headers, status = split_response_headers(error.stdout)
        # Signed redirect Location headers stay in memory and never reach diagnostics.
        error.stdout = status
        if resuming and partial_bytes(archive) > offset:
            validate_resume(headers, offset, None, archive)
        raise
    else:
        headers, status = split_response_headers(result.stdout)
        if resuming:
            if status == "416":
                return headers, status
            if partial_bytes(archive) > offset:
                validate_resume(headers, offset, None, archive)
            elif status != "206":
                raise subprocess.CalledProcessError(RANGE_UNSUPPORTED, "curl", output=status)
        return headers, status
    finally:
        print(f"Rust test artifact transfer attempt {attempt}: "
              f"{partial_bytes(archive)} bytes in {time.monotonic() - started:.3f}s", flush=True)


def is_transient(error):
    status = error.stdout or ""
    return error.returncode in TRANSIENT_CURL_EXITS or (
        error.returncode == HTTP_ERROR
        and (status in {"408", "429"} or re.fullmatch(r"5[0-9]{2}", status) is not None)
    )


def is_complete_after_416(archive, headers, expected_digest, deadline, curl_succeeded):
    if expected_digest is not None:
        try:
            verify(archive, expected_digest, deadline)
        except DownloadError:
            return False
        return True
    total = content_range_total(headers)
    if total is not None:
        return partial_bytes(archive) == total
    return curl_succeeded


def download_archive(url, config, archive, deadline, expected_digest=None):
    resume = True
    attempt = 0
    delay = RETRY_DELAY_SECONDS
    while True:
        attempt += 1
        offset = partial_bytes(archive)
        resuming = resume and offset > 0
        try:
            headers, status = transfer_attempt(url, config, archive, deadline, attempt, resume)
            if resuming and status == "416":
                if is_complete_after_416(archive, headers, expected_digest, deadline, True):
                    print("Rust test artifact already complete after HTTP 416", flush=True)
                    return
                print("Restarting Rust test artifact transfer from byte 0 after HTTP 416",
                      flush=True)
                archive.unlink(missing_ok=True)
                resume = False
                continue
            return
        except subprocess.CalledProcessError as error:
            if resuming and is_range_rejection(error):
                if (error.stdout or "") == "416" and is_complete_after_416(
                        archive, "", expected_digest, deadline, False):
                    print("Rust test artifact already complete after HTTP 416", flush=True)
                    return
                print("Restarting Rust test artifact transfer from byte 0 after range rejection "
                      f"(curl exit {error.returncode}, HTTP {error.stdout or 'unknown'})",
                      flush=True)
                archive.unlink(missing_ok=True)
                resume = False
                continue
            if not is_transient(error):
                raise
            print(f"Retrying Rust test artifact transfer after curl exit {error.returncode} "
                  f"(HTTP {error.stdout or 'unknown'})", flush=True)
            # Back off repeated failures without progress so fast errors
            # cannot turn the deadline into a tight loop of API requests.
            if partial_bytes(archive) > offset:
                delay = RETRY_DELAY_SECONDS
            time.sleep(min(delay, deadline.remaining()))
            deadline.remaining()
            delay = min(delay * 2, MAX_RETRY_DELAY_SECONDS)


def download():
    destination = {
        "merge-queue": Path("target/merge-queue-bundle"),
        "coverage": Path("target/coverage-bundle"),
    }[os.environ.get("RUST_TEST_BUNDLE", "merge-queue")]
    artifact_id = os.environ["ARTIFACT_ID"]
    digest = os.environ["ARTIFACT_DIGEST"]
    token = os.environ["GH_TOKEN"]
    if not artifact_id.isascii() or not artifact_id.isdecimal():
        raise DownloadError("Rust test bundle requires a numeric artifact ID")
    if not re.fullmatch(r"[0-9a-f]{64}", digest):
        raise DownloadError("Rust test bundle requires an artifact SHA-256 digest")

    repo = os.environ["GITHUB_REPOSITORY"]
    url = f"https://api.github.com/repos/{repo}/actions/artifacts/{artifact_id}/zip"
    started = time.monotonic()
    deadline = Deadline(started)
    with tempfile.TemporaryDirectory(prefix="rust-test-bundle-") as temporary:
        archive = Path(temporary) / "bundle.zip"
        print(f"Downloading Rust test artifact {artifact_id}", flush=True)
        config = f"header = {json.dumps('Authorization: Bearer ' + token)}\n"
        expected_digest = f"sha256:{digest}"
        download_archive(url, config, archive, deadline, expected_digest=expected_digest)
        downloaded = time.monotonic()
        verify(archive, expected_digest, deadline)
        verified = time.monotonic()
        extract(archive, destination, deadline)
        extracted = time.monotonic()
        print(f"Rust test artifact {artifact_id}: checksum {verified - downloaded:.3f}s, "
              f"extraction {extracted - verified:.3f}s, "
              f"total {extracted - started:.3f}s", flush=True)


if __name__ == "__main__":
    download()
