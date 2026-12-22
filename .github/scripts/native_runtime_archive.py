"""Verify, extract, and validate native runtime archives safely within a deadline."""
import hashlib
import os
from pathlib import PurePosixPath
import re
import stat
import subprocess
import zipfile


class DownloadError(RuntimeError):
    pass


HTTP_ERROR = 22
RANGE_UNSUPPORTED = 33


def partial_bytes(archive):
    return archive.stat().st_size if archive is not None and archive.is_file() else 0


def is_range_rejection(error):
    return error.returncode == RANGE_UNSUPPORTED or (
        error.returncode == HTTP_ERROR and (error.stdout or "") == "416"
    )


def split_response_headers(stdout):
    text = stdout or ""
    match = re.search(r"(?:^|\n)([0-9]{3})\Z", text)
    if not match:
        return text, ""
    return text[:match.start(1)], match.group(1)


def final_response_lines(headers):
    blocks = headers.replace("\r\n", "\n").strip().split("\n\n")
    return blocks[-1].splitlines() if blocks and blocks[-1] else []


def content_range_total(headers):
    lines = final_response_lines(headers)
    ranges = [line.partition(":")[2].strip() for line in lines
              if line.partition(":")[0].lower() == "content-range"]
    if len(ranges) != 1:
        return None
    match = re.fullmatch(r"bytes \*/(\d+)", ranges[0], re.I)
    return int(match.group(1)) if match else None


def validate_resume(headers, offset, total, archive):
    # curl follows redirects. Only the final response describes the appended bytes.
    lines = final_response_lines(headers)
    ranges = [line.partition(":")[2].strip() for line in lines
              if line.partition(":")[0].lower() == "content-range"]
    match = re.fullmatch(r"bytes (\d+)-(\d+)/(\d+)", ranges[0], re.I) if len(ranges) == 1 else None
    if match and lines and lines[0].split()[1:2] == ["206"]:
        start, end, size = map(int, match.groups())
        if start == offset <= end < size and total in (None, size):
            return
    # Discard any unverified suffix before retrying or checking a complete prefix.
    with archive.open("r+b") as output:
        output.truncate(offset)
    raise subprocess.CalledProcessError(RANGE_UNSUPPORTED, "curl")


def resolve_names(artifact_names, token):
    names = list(artifact_names)
    if not names:
        target = os.environ["NATIVE_RUNTIME_TARGET"]
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", target):
            raise DownloadError("invalid native runtime target")
        names = [f"native-runtime-{target}"]
    if (not token or len(set(names)) != len(names)
            or any(not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", n) for n in names)):
        raise DownloadError("invalid or duplicate artifact names or missing token")
    return names


def validate_artifact(matches):
    if len(matches) != 1 or matches[0].get("expired"):
        raise DownloadError("native runtime artifact missing or expired")
    artifact = matches[0]
    if not re.fullmatch(r"sha256:[0-9a-fA-F]{64}", artifact.get("digest") or ""):
        raise DownloadError("artifact requires a SHA256 digest")
    if not isinstance(artifact.get("id"), int):
        raise DownloadError("artifact requires a numeric id")
    return artifact


def format_error_detail(error, overall_seconds):
    if isinstance(error, (DownloadError, TimeoutError)):
        return str(error)
    if isinstance(error, subprocess.CalledProcessError):
        return f"curl exit status {error.returncode}"
    if isinstance(error, subprocess.TimeoutExpired):
        return f"overall {overall_seconds}-second deadline exhausted"
    return ""


def verify(archive, expected, deadline):
    digest = hashlib.sha256()
    with archive.open("rb") as source:
        while chunk := source.read(1024 * 1024):
            deadline.remaining()
            digest.update(chunk)
    if digest.hexdigest() != expected.split(":", 1)[1].lower():
        raise DownloadError("native runtime SHA256 mismatch")


def extract(archive, destination, deadline):
    destination = destination.resolve()
    with zipfile.ZipFile(archive) as source:
        entries = source.infolist()
        for entry in entries:
            name = entry.filename
            path = PurePosixPath(name)
            if ("\\" in name or path.is_absolute() or ".." in path.parts
                    or ":" in name or stat.S_ISLNK(entry.external_attr >> 16)):
                raise DownloadError("unsafe native runtime archive path")
            if not (destination / name).resolve().is_relative_to(destination):
                raise DownloadError("native runtime archive escapes destination")
        for entry in entries:
            deadline.remaining()
            output = destination / entry.filename
            if entry.is_dir():
                output.mkdir(parents=True, exist_ok=True)
                continue
            output.parent.mkdir(parents=True, exist_ok=True)
            with source.open(entry) as reader, output.open("wb") as writer:
                while chunk := reader.read(1024 * 1024):
                    deadline.remaining()
                    writer.write(chunk)
            mode = (entry.external_attr >> 16) & 0o777
            if mode:
                output.chmod(mode)
