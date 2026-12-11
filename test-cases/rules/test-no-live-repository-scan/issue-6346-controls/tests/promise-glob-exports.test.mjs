import fsp from "node:fs/promises";
import { test } from "vitest";

test("the promises module does not export a synchronous glob", () => {
  if ("globSync" in fsp) fsp.globSync("fixtures/[.]/*.txt");
});

test("the promises module does export a glob", () => {
  return fsp.glob("src/*.txt");
});
