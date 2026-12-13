"""Run a mixed SQL and graph check on copies of saved synthetic inputs."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
HELPERS = ROOT / "fixtures/napi/low-helper-recovery"
REPLAY = ROOT / "test-cases/rules/postgres-sql-verdicts/fixture/coverage-replay"


def materialize(root):
    shutil.copyfile(HERE / "rules.yml", root / ".no-mistakes.yml")
    for source in [HELPERS / "tsconfig.json", HELPERS / "schema.json", REPLAY / "schema.sql"]:
        shutil.copy(source, root)
    for index in range(1, 1001):
        destination = root / "src" / str(index)
        shutil.copytree(HELPERS / "src", destination)
        shutil.copyfile(REPLAY / "src/query.ts", destination / "replay.ts")
    shutil.copy(HERE / "entry.mts", root / "src/1")


def measure(binary, root, jobs, skip_insert):
    command = [
        binary, "check", "--root", root, "--jobs", str(jobs),
        "--verbose-timings", "--format", "json",
    ]
    if skip_insert:
        command.extend(["--skip", "postgres-idempotent-insert"])
    result = subprocess.run(command, stdout=subprocess.PIPE)
    # The saved workload has deliberate violations. A clean exit loses coverage.
    if result.returncode != 1:
        raise SystemExit(f"unexpected check exit {result.returncode}")
    report = json.loads(result.stdout)
    dependencies = [
        (finding["file"], finding["target"])
        for finding in report["rules"]
        if finding["rule"] == "forbidden-dependencies"
    ]
    if dependencies != [("src/1/entry.mts", "src/2/helpers.mts")]:
        raise SystemExit(f"unexpected forbidden dependencies: {dependencies}")
    digest = hashlib.sha256(result.stdout).hexdigest()
    print(f"jobs={jobs} skip_insert={skip_insert} findings={len(report['rules'])} "
          f"advisories={len(report['advisories'])} sha256={digest}", flush=True)
    return digest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("scratch", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=args.scratch) as directory:
        root = Path(directory)
        materialize(root)
        # Bracket the worker comparison and the rule control with full runs.
        hashes = {}
        for jobs, skip in [(4, False), (1, False), (1, False), (4, False),
                           (4, True), (4, True), (4, False)]:
            digest = measure(args.binary.resolve(), root, jobs, skip)
            if hashes.setdefault(skip, digest) != digest:
                raise SystemExit(f"report changed for skip_insert={skip}")


if __name__ == "__main__":
    main()
