"""Fetch the exact artifact uploaded by the merge-queue Rust build job."""

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time

from native_runtime_archive import DownloadError, extract, partial_bytes, verify


class Deadline:
    def __init__(self, started):
        # Leave time for failure diagnostics before the five-minute step limit.
        self.end = started + 285

    def remaining(self):
        seconds = self.end - time.monotonic()
        if seconds <= 0:
            raise TimeoutError("Rust test bundle download exceeded 285 seconds")
        return seconds


def download():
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
        try:
            subprocess.run(
                ["curl", "--disable", "--config", "-", "--fail", "--location",
                 "--silent", "--show-error", "--connect-timeout", "10",
                 "--output", str(archive), url],
                input=f"header = {json.dumps('Authorization: Bearer ' + token)}\n",
                text=True, check=True, timeout=deadline.remaining(),
            )
        finally:
            print(f"Rust test artifact {artifact_id}: {partial_bytes(archive)} bytes "
                  f"in {time.monotonic() - started:.3f}s (transfer)", flush=True)
        downloaded = time.monotonic()
        verify(archive, f"sha256:{digest}", deadline)
        verified = time.monotonic()
        extract(archive, Path("target/merge-queue-bundle"), deadline)
        extracted = time.monotonic()
        print(f"Rust test artifact {artifact_id}: checksum {verified - downloaded:.3f}s, "
              f"extraction {extracted - verified:.3f}s, "
              f"total {extracted - started:.3f}s", flush=True)


if __name__ == "__main__":
    download()
