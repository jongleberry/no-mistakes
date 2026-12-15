import { globSync } from "node:fs";
import defaultPath from "node:path";
import { join } from "node:path/posix";
import { test } from "vitest";

function boundedPosixJoinGlobFromFixtureCaller(cwd: string) {
  globSync(join("local", "!data", "*.txt"), { cwd });
}

test("a POSIX join keeps an interior exclamation mark literal", () => {
  boundedPosixJoinGlobFromFixtureCaller(defaultPath.join(import.meta.dirname, "fixtures"));
});
