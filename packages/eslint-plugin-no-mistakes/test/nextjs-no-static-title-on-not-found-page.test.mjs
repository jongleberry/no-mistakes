import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import { __dirname, plugin } from "./helpers.mjs";
import { pluginFindings } from "./diagnostic-snapshot.mjs";
const id = "nextjs-no-static-title-on-not-found-page";

const cases = [
  ["mutable", 0, "app/lab/page.js"],
  ["type-export", 1, "app/lab/page.ts"],
  ["import-equals", 0, "app/lab/page.ts"],
  ["field", 0, "app/lab/page.js"],
  ["specifiers", 1, "app/lab/page.js"],
  ["satisfies", 1, "app/lab/page.ts"],
  ["mixed", 0, "app/lab/page.js"],
  ["named", 1, "app/lab/page.js"],
  ["computed-title", 1, "app/lab/page.js"],
  ["default-import", 0, "app/lab/page.js"],
  ["top", 0, "app/lab/page.js"],
  ["unknown-value", 0, "app/lab/page.js"],
  ["other-helper", 0, "app/lab/page.js"],
  ["unrelated", 0, "app/lab/page.js"],
  ["nested", 0, "app/lab/page.js"],
  ["arrow", 1, "app/lab/page.js"],
  ["computed", 0, "app/lab/page.js"],
  ["spread", 0, "app/lab/page.js"],
  ["literal", 1, "app/lab/page.js"],
  ["helper", 1, "app/lab/page.js"],
  ["robots", 0, "app/lab/page.js"],
  ["dynamic", 0, "app/lab/page.js"],
  ["public", 0, "app/lab/page.js"],
  ["same", 0, "app/lab/page.js"],
  ["shadow", 0, "app/lab/page.js"],
  ["other", 0, "app/lab/page.js"],
  ["unknown", 0, "app/lab/page.js"],
  ["layout", 0, "app/lab/layout.js"],
  ["opaque", 0, "app/lab/page.js"],
  ["suppressed", 0, "app/lab/page.js"],
];
it("is opt-in", () => {
  expect(plugin.rules[id]).toBeDefined();
  for (const config of Object.values(plugin.configs))
    expect(config.rules["no-mistakes/" + id]).toBeUndefined();
});
it("checks saved examples", async () => {
  const results = {};
  for (const [name, count, filename] of cases) {
    const code = readFileSync(
      resolve(
        __dirname,
        "../../../test-cases/eslint-snippets/fixture/nextjs-no-static-title-on-not-found-page",
        name + (filename.endsWith(".ts") ? ".ts" : ".js"),
      ),
      "utf8",
    );
    const findings = pluginFindings(
      code,
      id,
      { helpers: ["build"], publicTitle: "Unavailable" },
      filename,
    );
    expect(findings, name).toHaveLength(count);
    results[name] = findings;
  }
  await expect(JSON.stringify(results, null, 2) + "\n").toMatchFileSnapshot(
    "snapshots/" + id + ".snap",
  );
});
