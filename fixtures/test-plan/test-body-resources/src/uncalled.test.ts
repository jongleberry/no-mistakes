import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

function loadLegacyOrder() {
  return readFileSync("data/uncalled.json", "utf8");
}

function loadConfiguredOrder() {
  return readFileSync(process.env.ORDER_FILE ?? "", "utf8");
}

() => readFileSync("data/uncalled.json", "utf8");

test("counts loaders without running them", () => {
  const loaders = [() => readFileSync("data/uncalled.json", "utf8")];
  expect(loaders.length).toBe(1);
});
