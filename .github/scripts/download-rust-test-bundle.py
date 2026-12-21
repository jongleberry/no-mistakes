"""Fetch the exact artifact uploaded by a Rust test or coverage build job."""

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time

from native_runtime_archive import DownloadError, extract, partial_bytes, verify

# Leave time for verification and failure diagnostics within the five-minute step.
OVERALL_SECONDS = 285
FIRST_ATTEMPT_SECONDS = 120
ATTEMPTS = 2
STALL_SECONDS = 15
MIN_BYTES_PER_SECOND = 512 * 1024
TRANSIENT_CURL_EXITS = {6, 7, 18, 28, 52, 55, 56}
HTTP_ERROR = 22


class Deadline:
    def __init__(self, started):
        self.end = started + OVERALL_SECONDS

    def remaining(self):
        seconds = self.end - time.monotonic()
        if seconds <= 0:
            raise TimeoutError(f"Rust test bundle download exceeded {OVERALL_SECONDS} seconds")
        return seconds


def transfer_attempt(url, config, archive, deadline, attempt):
    archive.unlink(missing_ok=True)
    # Curl exit 28 takes the transient retry path before the shared deadline.
    limit = ["--max-time", str(FIRST_ATTEMPT_SECONDS)] if attempt == 1 else []
    timeout = deadline.remaining()
    started = time.monotonic()
    try:
        subprocess.run(
            ["curl", "--disable", "--config", "-", "--fail", "--location",
             "--silent", "--show-error", "--connect-timeout", "10", "--no-buffer", *limit,
             "--speed-limit", str(MIN_BYTES_PER_SECOND), "--speed-time", str(STALL_SECONDS),
             "--write-out", "%{http_code}", "--output", str(archive), url],
            input=config, stdout=subprocess.PIPE, text=True, check=True, timeout=timeout,
        )
    finally:
        print(f"Rust test artifact transfer attempt {attempt}/{ATTEMPTS}: "
              f"{partial_bytes(archive)} bytes in {time.monotonic() - started:.3f}s", flush=True)


def is_transient(error):
    status = error.stdout or ""
    return error.returncode in TRANSIENT_CURL_EXITS or (
        error.returncode == HTTP_ERROR
        and (status in {"408", "429"} or re.fullmatch(r"5[0-9]{2}", status) is not None)
    )


def download_archive(url, config, archive, deadline):
    for attempt in range(1, ATTEMPTS + 1):
        try:
            transfer_attempt(url, config, archive, deadline, attempt)
            return
        except subprocess.CalledProcessError as error:
            if attempt == ATTEMPTS or not is_transient(error):
                raise
            print(f"Retrying Rust test artifact transfer after curl exit {error.returncode} "
                  f"(HTTP {error.stdout or 'unknown'})", flush=True)
            time.sleep(min(1, deadline.remaining()))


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
        download_archive(url, config, archive, deadline)
        downloaded = time.monotonic()
        verify(archive, f"sha256:{digest}", deadline)
        verified = time.monotonic()
        extract(archive, destination, deadline)
        extracted = time.monotonic()
        print(f"Rust test artifact {artifact_id}: checksum {verified - downloaded:.3f}s, "
              f"extraction {extracted - verified:.3f}s, "
              f"total {extracted - started:.3f}s", flush=True)


if __name__ == "__main__":
    download()
