"""Check the archives produced by the release Cargo dry run."""

from pathlib import Path, PurePosixPath
import sys
import tarfile

MAX_BYTES = 5_000_000
EXCLUDED_DIRECTORIES = {
    "tests",
    "benches",
    "fixtures",
    "test-cases",
    "snapshots",
    "integration_tests",
}


def excluded_path(archive: tarfile.TarFile) -> str | None:
    for member in archive:
        path = PurePosixPath(member.name)
        # Ignore the crate-name/version directory that wraps every archive.
        directories = path.parts[1:] if member.isdir() else path.parts[1:-1]
        if EXCLUDED_DIRECTORIES.intersection(directories):
            return member.name
        if path.name in {"AGENTS.md", "tests.rs"} or path.name.endswith("_tests.rs"):
            return member.name
    return None


def main() -> int:
    archives = sorted(Path("target/package").glob("*.crate"))
    if not archives:
        print("No Cargo archives found in target/package. Run the Cargo dry run first.", file=sys.stderr)
        return 1

    failed = False
    for path in archives:
        size = path.stat().st_size
        if size > MAX_BYTES:
            print(f"{path.name} is {size} bytes, exceeding the {MAX_BYTES}-byte budget.", file=sys.stderr)
            failed = True
        with tarfile.open(path, "r:gz") as archive:
            excluded = excluded_path(archive)
        if excluded:
            print(f"{path.name} contains {excluded}. Update the Cargo.toml package exclusions.", file=sys.stderr)
            failed = True
    if not failed:
        print(f"Checked {len(archives)} Cargo archives against the content rules and {MAX_BYTES}-byte budget.")
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
