"""Check literal Rust includes without letting rustfmt follow child modules."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import subprocess
import sys

EXCLUDED = ("fixtures", "test-cases")
BASELINE = Path(".ast-grep/included-rust-baseline.txt")


def targets():
    result = subprocess.run(
        ["ast-grep", "run", "-l", "rust", "-p", "include!($PATH)",
         "--json=stream", *(arg for name in EXCLUDED for arg in ("--globs", f"!**/{name}/**")), "."],
        capture_output=True, text=True,
    )
    if result.returncode == 1 and not result.stderr and not result.stdout:
        return set()
    if result.returncode:
        sys.exit(result.stderr or "ast-grep failed")
    paths = set()
    for line in result.stdout.splitlines():
        match = json.loads(line)
        token = match["metaVariables"]["single"]["PATH"]["text"]
        raw = re.fullmatch(r'r(#*)"(.*)"\1', token, re.DOTALL)
        if raw:
            literal = raw[2]
        elif token.startswith('"'):
            literal = json.loads(token)
        else:
            continue
        path = Path(match["file"]).parent / literal
        relative = Path(os.path.relpath(path))
        if any(name in relative.parts for name in EXCLUDED):
            continue
        if ".." in relative.parts or not path.resolve().is_relative_to(Path.cwd()):
            sys.exit(f"Include outside repository: {path}")
        paths.add(relative.as_posix())
    return paths


def check(command, paths):
    # Amortize startup over many files. Isolate parse errors so a fragment
    # cannot hide a formatting failure elsewhere in the same batch.
    result = subprocess.run([*command, "--check", "--files-with-diff", "--", *paths],
                            capture_output=True, text=True)
    if result.returncode == 0:
        return {}
    if result.returncode == 1 and result.stdout and not result.stderr:
        return {Path(line).relative_to(Path.cwd()).as_posix(): "diff"
                for line in result.stdout.splitlines()}
    if result.returncode == 1 and "error:" in result.stderr and " --> " in result.stderr:
        if len(paths) == 1:
            return {paths[0]: "fragment"}
        mid = len(paths) // 2
        return check(command, paths[:mid]) | check(command, paths[mid:])
    sys.exit(f"rustfmt failed for {paths}: {result.stderr or result.stdout}")


def baseline(base):
    allowed = set(BASELINE.read_text().splitlines())
    if base:
        listing = subprocess.check_output(["git", "ls-tree", base, "--", str(BASELINE)])
        if listing:
            old = subprocess.check_output(["git", "show", f"{base}:{BASELINE}"], text=True)
            added = allowed.difference(old.splitlines())
            if added:
                sys.exit("New baseline entries:\n" + "\n".join(sorted(added)))
    return allowed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", help="Reject additions to this commit's existing baseline")
    parser.add_argument("--write", action="store_true", help="Format included files and clear the baseline")
    args = parser.parse_args()
    allowed = baseline(args.base)
    command = ["rustfmt", "--edition", "2021", "--config", "skip_children=true"]
    files = sorted(targets())
    results = {path: "missing" for path in files if not Path(path).is_file()}
    present = [path for path in files if path not in results]
    batches = [present[i:i + 64] for i in range(0, len(present), 64)]
    with ThreadPoolExecutor(max_workers=4) as pool:
        for batch in pool.map(lambda paths: check(command, paths), batches):
            results.update(batch)
    dirty = {path for path, state in results.items() if state == "diff"}
    skipped = sorted(results.keys() - dirty)
    for path in skipped:
        print(f"Not checked ({results[path]}): {path}")
    print(f"{len(files)} includes, {len(skipped)} not checked, {len(dirty)} need formatting")
    if args.write:
        for batch in batches:
            changed = [path for path in batch if path in dirty]
            if changed:
                subprocess.run([*command, "--", *changed], check=True)
        BASELINE.write_text("")
        return
    for path in sorted(dirty - allowed):
        print(f"Needs rustfmt: {path}")
    for path in sorted(allowed - dirty):
        print(f"Remove from {BASELINE}: {path}")
    if dirty != allowed:
        sys.exit(1)


if __name__ == "__main__":
    main()
