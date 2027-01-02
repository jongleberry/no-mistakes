import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { it, expect } from "vitest";
import { shared } from "../src/shared.mts";

const base = fileURLToPath(new URL("../", import.meta.url));

it("known static path", () => {
  expect(shared).toBeTruthy();
  expect(readFileSync(`${base}/palette.txt`, "utf8")).toBeTruthy();
});
