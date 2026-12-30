"""Check the archives produced by the release Cargo dry run."""

import argparse
import re
import sys
import tarfile
from pathlib import Path, PurePosixPath

MAX_BYTES = 5_000_000
EXCLUDED_DIRECTORIES = {
    "tests",
    "benches",
    "fixtures",
    "test-cases",
    "snapshots",
    "integration_tests",
}


# The CLI analyzes other projects' tests. Its runtime modules include these names.
CORE_RUNTIME_FILES = {
    # These modules compute fixture dependencies for Rust test plans.
    "src/codebase/dependencies/graph/rust_test_facts/test_modules/fixtures/demand.rs",
    "src/codebase/dependencies/graph/rust_test_facts/test_modules/fixtures/index.rs",
    "src/codebase/dependencies/graph/rust_test_facts/test_modules/fixtures/reachability.rs",
    "src/codebase/rules/markdown_eval_tests.rs",
    "src/codebase/rules/require_storybook_stories/colocated_tests.rs",  # Required by older tags on release resume.
    "src/codebase/testing_analysis/discovered_tests.rs",
    "src/integration_tests.rs",
    "src/playwright/playwright_tests.rs",
    "src/tests/prepared_plan/scope_runner_tests.rs",
}


def is_excluded(path: PurePosixPath, is_directory: bool) -> bool:
    crate_root, *relative = path.parts
    directories = relative if is_directory else relative[:-1]
    # Resumed releases before the split packaged the analyzer in no-mistakes.
    if re.match(r"no-mistakes(?:-core)?-\d+\.", crate_root):
        if "/".join(relative) in CORE_RUNTIME_FILES:
            return False
        # Judge the paths inside these runtime trees by the usual exclusions.
        if directories[:2] in (["src", "tests"], ["src", "integration_tests"]):
            directories = directories[2:]
        if relative == ["src", "runner_config_access.rs"]:
            return True
        if relative[:2] == ["src", "integration_tests"]:
            if len(relative) > 2 and relative[2].startswith("tests_"):
                return True
            if relative[2:] == ["test_support.rs"]:
                return True

    return (
        bool(EXCLUDED_DIRECTORIES.intersection(directories))
        or path.name in {"AGENTS.md", "tests.rs"}
        or path.name.endswith("_tests.rs")
    )


def excluded_path(archive: tarfile.TarFile) -> str | None:
    for member in archive:
        if is_excluded(PurePosixPath(member.name), member.isdir()):
            return member.name
    return None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive_dir", type=Path, help="directory containing .crate archives")
    archive_dir = parser.parse_args().archive_dir
    archives = sorted(archive_dir.glob("*.crate"))
    if not archives:
        print(f"No Cargo archives found in {archive_dir}. Run the Cargo dry run first.", file=sys.stderr)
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
