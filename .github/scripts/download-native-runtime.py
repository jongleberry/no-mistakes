"""Download exact native runtime artifacts within one verified, bounded invocation."""
from contextlib import suppress
from dataclasses import dataclass, field
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
from typing import Optional

SCRIPT_DIR = str(Path(__file__).resolve().parent)
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)
from native_runtime_archive import (
    DownloadError, extract, format_error_detail, partial_bytes, resolve_names,
    validate_artifact, verify,
)

# 177-228 MB at ~1 MB/s needs ~228s; progress checks keep slow transfers alive.
OVERALL_SECONDS = 300
DOWNLOAD_ATTEMPTS = 3
STALL_SECONDS = 15
PROGRESS_POLL_SECONDS = 0.2
# Timeouts and connection drops. HTTP failures (22) and range rejection (33) are separate.
TRANSIENT_CURL_EXITS = {6, 7, 18, 28, 35, 52, 55, 56}
HTTP_ERROR = 22
RANGE_UNSUPPORTED = 33


class StallTimeoutError(TimeoutError):
    pass


class Deadline:
    def __init__(self):
        self.end = time.monotonic() + OVERALL_SECONDS

    def remaining(self):
        remaining = self.end - time.monotonic()
        if remaining <= 0:
            raise TimeoutError(f"native runtime download exceeded {OVERALL_SECONDS} seconds")
        return remaining


def metadata(url, token, deadline, progress=None):
    for attempt in range(DOWNLOAD_ATTEMPTS):
        if progress is not None:
            progress["attempts"] += 1
        try:
            result = subprocess.run([
                "curl", "--config", "-", "--fail", "--silent", "--show-error",
                "--ssl-revoke-best-effort", "--connect-timeout", "10", "--max-time", "10",
                "--write-out", "\n%{http_code}", url,
            ], input=f"header = {json.dumps('Authorization: Bearer ' + token)}\n"
               'header = "Accept: application/vnd.github+json"\n'
               'header = "X-GitHub-Api-Version: 2022-11-28"\n',
               text=True, stdout=subprocess.PIPE, check=True, timeout=deadline.remaining())
            # The status follows the body on its own line; --fail leaves only the status on HTTP errors.
            return json.loads(result.stdout.rpartition("\n")[0])
        except subprocess.CalledProcessError as error:
            error.stdout = (error.stdout or "").strip()
            if attempt + 1 == DOWNLOAD_ATTEMPTS or not is_transient_transfer_error(error):
                raise
            remaining = deadline.remaining()
            print(f"native runtime download retrying metadata (attempt {attempt + 1}/"
                  f"{DOWNLOAD_ATTEMPTS} curl exit {error.returncode}"
                  f"{' HTTP ' + error.stdout if error.stdout else ''})", file=sys.stderr)
            time.sleep(min(2 ** attempt, remaining))


def resolve_artifact(repo, run_id, name, token, deadline, progress=None):
    matches = []
    for page in range(1, 11):
        url = (f"https://api.github.com/repos/{repo}/actions/runs/{run_id}/artifacts"
               f"?per_page=100&page={page}")
        artifacts = metadata(url, token, deadline, progress).get("artifacts")
        if not isinstance(artifacts, list):
            raise DownloadError("invalid artifact catalog")
        matches.extend(a for a in artifacts if a.get("name") == name)
        if len(matches) > 1:
            raise DownloadError("ambiguous native runtime artifact")
        if len(artifacts) < 100:
            break
    else:
        raise DownloadError("artifact catalog exceeds 10 pages")
    return validate_artifact(matches)


def download_command(url, archive, resume):
    command = [
        "curl", "--config", "-", "--fail", "--location", "--silent", "--show-error",
        "--no-buffer", "--ssl-revoke-best-effort", "--connect-timeout", "10",
    ]
    # Each attempt is a new process so resume works before curl 8.17.
    if resume:
        command.extend(["--continue-at", "-"])
    command.extend(["--write-out", "%{http_code}", "--output", str(archive), url])
    return command


def is_transient_transfer_error(error):
    return error.returncode in TRANSIENT_CURL_EXITS or (
        error.returncode == HTTP_ERROR
        and re.fullmatch(r"429|5[0-9]{2}", error.stdout or "") is not None
    )


def is_range_rejection(error):
    return error.returncode == RANGE_UNSUPPORTED or (
        error.returncode == HTTP_ERROR and (error.stdout or "") == "416"
    )


def run_transfer_process(command, config, archive, deadline):
    deadline.remaining()
    process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        with suppress(BrokenPipeError):
            process.stdin.write(config)
        with suppress(BrokenPipeError):
            process.stdin.close()
        received = partial_bytes(archive)
        last_progress = time.monotonic()
        while process.poll() is None:
            deadline.remaining()
            time.sleep(PROGRESS_POLL_SECONDS)
            current = partial_bytes(archive)
            now = time.monotonic()
            if current > received:
                received = current
                last_progress = now
            elif now - last_progress >= STALL_SECONDS:
                raise StallTimeoutError(
                    f"no new bytes for {STALL_SECONDS} seconds after {received} bytes")
        stdout = process.stdout.read()
        if process.returncode != 0:
            raise subprocess.CalledProcessError(process.returncode, command, output=stdout)
        return subprocess.CompletedProcess(command, process.returncode, stdout)
    except BaseException:
        if process.poll() is None:
            with suppress(ProcessLookupError):
                process.kill()
            process.wait()
        raise
    finally:
        process.stdout.close()


def preserve_partial(archive):
    preserved = archive.with_name(archive.name + ".partial")
    archive.replace(preserved)
    return preserved


def download(repo, artifact, token, archive, deadline, progress=None):
    url = f"https://api.github.com/repos/{repo}/actions/artifacts/{artifact['id']}/zip"
    config = f"header = {json.dumps('Authorization: Bearer ' + token)}\n"
    name = artifact.get("name")
    try:
        transfer(url, archive, config, deadline, resume=True, progress=progress, artifact_name=name)
    except subprocess.CalledProcessError as error:
        received = partial_bytes(archive)
        if not is_range_rejection(error) or received == 0:
            raise
        try:
            verify(archive, artifact["digest"], deadline)
        except DownloadError:
            pass
        else:
            print(f"native runtime download using complete {name or archive.name} after "
                  f"the endpoint rejected a range request with {received} bytes present",
                  file=sys.stderr)
            return
        preserved = preserve_partial(archive)
        print(f"native runtime download cannot resume {name or archive.name}: the artifact "
              f"endpoint rejected HTTP range requests after {received} bytes; preserved those "
              f"bytes in {preserved.name} and restarting from byte 0", file=sys.stderr)
        transfer(url, archive, config, deadline, resume=False, progress=progress, artifact_name=name)


def transfer(url, archive, config, deadline, resume, progress=None, artifact_name=None):
    label = artifact_name or archive.name
    for attempt in range(DOWNLOAD_ATTEMPTS):
        if progress is not None:
            progress["attempts"] += 1
        if not resume:
            with suppress(FileNotFoundError):
                archive.unlink()
        try:
            run_transfer_process(download_command(url, archive, resume), config, archive, deadline)
            return
        except StallTimeoutError as error:
            if attempt + 1 == DOWNLOAD_ATTEMPTS:
                raise
            reason = str(error)
        except subprocess.CalledProcessError as error:
            if attempt + 1 == DOWNLOAD_ATTEMPTS or not is_transient_transfer_error(error):
                raise
            reason = f"curl exit {error.returncode}"
        remaining = deadline.remaining()
        print(f"native runtime download retrying {label} (attempt {attempt + 1}/{DOWNLOAD_ATTEMPTS} "
              f"{reason}, {partial_bytes(archive)} bytes received)", file=sys.stderr)
        time.sleep(min(2 ** attempt, remaining))


@dataclass
class RunState:
    stage: str = "metadata"
    success: bool = False
    completed: list = field(default_factory=list)
    temporary: Optional[tempfile.TemporaryDirectory] = None
    active: Optional[str] = None
    archive: Optional[Path] = None
    failed: Optional[dict] = None


def main(artifact_names=()):
    started = stage_started = time.monotonic()
    timings = {name: 0 for name in ("metadata", "download", "digest", "extraction")}
    state = RunState()
    progress = {"attempts": 0}
    try:
        repo, run_id, token = (os.environ["GITHUB_REPOSITORY"],
                               os.environ["NATIVE_RUNTIME_RUN_ID"], os.environ["GH_TOKEN"])
        if not re.fullmatch(r"[\w.-]+/[\w.-]+", repo) or not run_id.isdigit():
            raise DownloadError("invalid repository or run id")
        names = resolve_names(artifact_names, token)
        deadline = Deadline()
        for active in names:
            state.active = active
            state.archive = None
            progress, artifact_timings = {"attempts": 0}, {}
            for stage in timings:
                state.stage = stage
                progress["attempts"] = 0
                stage_started = time.monotonic()
                if stage == "metadata":
                    artifact = resolve_artifact(repo, run_id, active, token, deadline, progress)
                    state.temporary = tempfile.TemporaryDirectory(prefix="native-runtime-")
                    state.archive = Path(state.temporary.name) / "runtime.zip"
                elif stage == "download":
                    download(repo, artifact, token, state.archive, deadline, progress=progress)
                elif stage == "digest":
                    verify(state.archive, artifact["digest"], deadline)
                else:
                    extract(state.archive, Path("target/debug"), deadline)
                elapsed = time.monotonic() - stage_started
                timings[stage] += elapsed
                artifact_timings[stage] = elapsed
            state.temporary.cleanup()
            state.temporary = None
            state.completed.append({"name": active, "seconds": artifact_timings})
        state.success = True
        return 0
    except Exception as error:
        timings[state.stage] += time.monotonic() - stage_started
        detail = format_error_detail(error, OVERALL_SECONDS)
        if state.active is not None:
            state.failed = {
                "name": state.active,
                "stage": state.stage,
                "attempts": progress["attempts"],
                "bytes": partial_bytes(state.archive),
            }
        target = f" for {state.active}" if state.active else ""
        print(f"native runtime download failed during {state.stage}{target}: "
              f"{type(error).__name__}: {detail}", file=sys.stderr)
        return 1
    finally:
        if state.temporary is not None:
            state.temporary.cleanup()
        report = {"success": state.success, "artifacts": state.completed,
                  "seconds": {**timings, "total": time.monotonic() - started}}
        if state.failed is not None:
            report["failed"] = state.failed
        print(json.dumps(report), flush=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
