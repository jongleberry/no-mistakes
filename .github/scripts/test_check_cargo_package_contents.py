"""Exercise the release guard against synthetic Cargo archives."""

import subprocess
import sys
import tarfile
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

SCRIPT = Path(__file__).with_name("check-cargo-package-contents.py")
FIXTURES = SCRIPT.parents[2] / "fixtures" / "cargo-package-contents"
ARCHIVE_NAME = "no-mistakes-1.2.3.crate"
BYTE_BUDGET = 5_000_000


def fixture_members(name: str) -> list[str]:
    members = (FIXTURES / name).read_text(encoding="utf-8").splitlines()
    if not any(member.strip() for member in members):
        raise ValueError(f"Cargo archive path fixture {name} has no non-whitespace paths")
    return members


def write_archive(path: Path, members: list[str]) -> None:
    with tarfile.open(path, "w:gz") as archive:
        for member in members:
            archive.addfile(tarfile.TarInfo(member))


def run_guard(directory: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SCRIPT), str(directory)],
        capture_output=True,
        text=True,
        timeout=10,
    )


class CargoPackageContentsTests(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = Path(self.enterContext(TemporaryDirectory()))

    def test_accepts_cli_runtime_allowlist_and_carve_outs(self) -> None:
        write_archive(self.directory / ARCHIVE_NAME, fixture_members("accepted.txt"))

        result = run_guard(self.directory)

        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Checked 1 Cargo archives", result.stdout)

    def test_rejects_packaged_test_paths(self) -> None:
        for member in fixture_members("rejected.txt"):
            with self.subTest(member=member):
                archive_name = f"{member.split('/', 1)[0]}.crate"
                with TemporaryDirectory(dir=self.directory) as directory:
                    archive_dir = Path(directory)
                    write_archive(archive_dir / archive_name, [member])

                    result = run_guard(archive_dir)

                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn(f"{archive_name} contains {member}.", result.stderr)

    def test_accepts_archive_at_budget(self) -> None:
        self.assertEqual(self.run_guard_at_size(BYTE_BUDGET).returncode, 0)

    def test_rejects_archive_over_budget(self) -> None:
        result = self.run_guard_at_size(BYTE_BUDGET + 1)

        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(f"{ARCHIVE_NAME} is {BYTE_BUDGET + 1} bytes", result.stderr)

    def test_rejects_empty_archive_directory(self) -> None:
        result = run_guard(self.directory)

        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("No Cargo archives found", result.stderr)

    def test_rejects_empty_path_fixture(self) -> None:
        with self.assertRaises(ValueError):
            fixture_members("empty.txt")

    def test_rejects_whitespace_path_fixture(self) -> None:
        with self.assertRaises(ValueError):
            fixture_members("whitespace.txt")

    def run_guard_at_size(self, size: int) -> subprocess.CompletedProcess[str]:
        path = self.directory / ARCHIVE_NAME
        write_archive(path, fixture_members("accepted.txt"))
        # Gzip allows trailing zero padding. Use it to hit the exact file size.
        with path.open("r+b") as archive:
            archive.truncate(size)
        return run_guard(self.directory)
