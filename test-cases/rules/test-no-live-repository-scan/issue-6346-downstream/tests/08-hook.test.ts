import { mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { beforeEach, test } from "vitest";

let scratch: string;
beforeEach(() => {
  scratch = mkdtempSync(path.join(tmpdir(), "hook-"));
});

function listParent(file: string) {
  return readdirSync(path.dirname(file));
}

test("lists the parent of the saved path", () => {
  const file = path.join(scratch, "item.json");
  return listParent(file);
});
