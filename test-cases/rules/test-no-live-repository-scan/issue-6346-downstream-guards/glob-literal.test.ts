import { globSync } from "tinyglobby";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

function list(worktreeRoot: string) {
  return globSync(["**/*.json"], { cwd: worktreeRoot });
}

list(mkdtempSync(join(tmpdir(), "literal-")));
