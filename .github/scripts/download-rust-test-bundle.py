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
    final_response_lines, is_range_rejection, partial_bytes, split_response_headers, validate_resume, verify,
)

# Leave time for verification and failure diagnostics within the five-minute step.
OVERALL_SECONDS = 285
FIRST_ATTEMPT_SECONDS = 120
ATTEMPTS = 6
RETRY_DELAY_SECONDS = 1
STALL_SECONDS = 15
MIN_BYTES_PER_SECOND = 512 * 1024
TRANSIENT_CURL_EXITS = {6, 7, 18, 28, 35, 52, 55, 56}


class Deadline:
    def __init__(self, started):
        self.end = started + OVERALL_SECONDS

    def remaining(self):
        seconds = self.end - time.monotonic()
        if seconds <= 0:
            raise TimeoutError(f"Rust test bundle download exceeded {OVERALL_SECONDS} seconds")
        return seconds


# Spend at most the two reconnects a continuous slow stream already incurs
# at 120s and 241s. After that, only curl's stall guard and the deadline apply.
RATE_RETRIES = 2


class SlowTransfer(subprocess.CalledProcessError):
    pass


def behind_schedule(headers, offset, size, elapsed, remaining):
    lines = final_response_lines(headers)
    if not lines or size <= offset:
        return False
    if offset:
        pattern = rf"content-range:\s*bytes {offset}-\d+/(\d+)"
        status = "206"
    else:
        pattern = r"content-length:\s*(\d+)"
        status = "200"
    if lines[0].split()[1:2] != [status]:
        return False
    for line in lines[1:]:
        match = re.fullmatch(pattern, line.strip(), re.I)
        if match:
            return (int(match[1]) - size) * elapsed > (size - offset) * remaining
    return False


def run_curl(args, config, archive, offset, started, deadline, probe):
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="latin-1") as process:
        try:
            timeout = deadline.remaining()
            sample_rate = probe and timeout > STALL_SECONDS
            if sample_rate:
                timeout = STALL_SECONDS
            try:
                output, _ = process.communicate(config, timeout=timeout)
            except subprocess.TimeoutExpired as sample:
                if not sample_rate:
                    raise
                # TimeoutExpired exposes raw bytes even in text mode. Keep
                # redirect headers in memory, including on a fatal timeout.
                headers = (sample.output or b"").decode("latin-1")
                remaining = deadline.remaining()
                if behind_schedule(headers, offset, partial_bytes(archive),
                                   time.monotonic() - started, remaining):
                    process.kill()
                    output, _ = process.communicate()
                    raise SlowTransfer(28, "curl", output=output) from None
                output, _ = process.communicate(timeout=deadline.remaining())
        except BaseException:
            if process.poll() is None:
                process.kill()
            raise
        if process.returncode:
            raise subprocess.CalledProcessError(process.returncode, "curl", output=output)
        return output


def transfer_attempt(url, config, archive, deadline, attempt, resume=True, rate_retries=0):
    if not resume:
        archive.unlink(missing_ok=True)
    offset = partial_bytes(archive)
    resuming = resume and offset > 0
    # Curl exit 28 takes the transient retry path before the shared deadline.
    probe = attempt < ATTEMPTS and rate_retries < RATE_RETRIES
    limit = ["--max-time", str(FIRST_ATTEMPT_SECONDS)] if probe else []
    extra = ["--continue-at", "-"] if resuming else []
    started = time.monotonic()
    try:
        output = run_curl(
            ["curl", "--disable", "--config", "-", "--fail", "--location",
             "--silent", "--show-error", "--connect-timeout", "10", "--no-buffer", *limit,
             "--speed-limit", str(MIN_BYTES_PER_SECOND), "--speed-time", str(STALL_SECONDS),
             *extra, "--dump-header", "-", "--write-out", "%{http_code}", "--output", str(archive), url],
            config, archive, offset, started, deadline, probe,
        )
    except subprocess.CalledProcessError as error:
        headers, status = split_response_headers(error.stdout)
        # Signed redirect Location headers stay in memory and never reach diagnostics.
        error.stdout = status
        if resuming and partial_bytes(archive) > offset:
            validate_resume(headers, offset, None, archive)
        raise
    else:
        headers, status = split_response_headers(output)
        if resuming:
            if status == "416":
                return headers, status
            if partial_bytes(archive) > offset:
                validate_resume(headers, offset, None, archive)
            elif status != "206":
                raise subprocess.CalledProcessError(RANGE_UNSUPPORTED, "curl", output=status)
        return headers, status
    finally:
        print(f"Rust test artifact transfer attempt {attempt}/{ATTEMPTS}: "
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
    rate_retries = 0
    attempt = 1
    while attempt <= ATTEMPTS:
        resuming = resume and partial_bytes(archive) > 0
        try:
            headers, status = transfer_attempt(url, config, archive, deadline, attempt, resume,
                                               rate_retries)
            if resuming and status == "416":
                if is_complete_after_416(archive, headers, expected_digest, deadline, True):
                    print("Rust test artifact already complete after HTTP 416", flush=True)
                    return
                print("Restarting Rust test artifact transfer from byte 0 after HTTP 416",
                      flush=True)
                archive.unlink(missing_ok=True)
                resume = False
                if attempt < ATTEMPTS:
                    attempt += 1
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
                if attempt < ATTEMPTS:
                    attempt += 1
                continue
            if attempt == ATTEMPTS or not is_transient(error):
                raise
            if isinstance(error, SlowTransfer):
                rate_retries += 1
            print(f"Retrying Rust test artifact transfer after curl exit {error.returncode} "
                  f"(HTTP {error.stdout or 'unknown'})", flush=True)
            time.sleep(min(RETRY_DELAY_SECONDS, deadline.remaining()))
            attempt += 1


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
