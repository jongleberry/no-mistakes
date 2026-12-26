import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import { __dirname, fixture, lint, runOxlint } from "./helpers.mjs";
import { eslintFindings, oxlintFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";

const root = resolve(__dirname, "../../..");
const directory = "ordinary-playwright";
const base = `test-cases/eslint-snippets/fixture/${directory}`;
const config = `${base}/oxlint.json`;
const { rules } = JSON.parse(readFileSync(resolve(root, config), "utf8"));

it("agrees on ordinary Playwright calls, JSX and shadowed visibility results", async () => {
  const files = ["spec.ts", "tsx"].flatMap((suffix) => [`valid.${suffix}`, `invalid.${suffix}`]);
  files.push("shadow-valid.spec.ts", "shadow-invalid.spec.ts");
  files.push("generator-valid.spec.ts", "generator-invalid.spec.ts");
  const ox = runOxlint({
    cwd: root,
    config,
    files: files.map((file) => `${base}/e2e/${file}`),
  });
  expect(ox.status, ox.stderr).toBe(1);
  const cases = files.map((file) => {
    const filename = `e2e/${file}`;
    const code = fixture(`${directory}/${filename}`);
    const eslint = eslintFindings(lint(code, rules, filename), filename);
    const oxlint = oxlintFindings(ox.forFile(resolve(root, base, filename)), filename);
    expect(
      oxlint.map(({ code, line, column, message }) => [code, line, column, message]).sort(),
    ).toEqual(
      eslint
        .map(({ ruleId, line, column, message }) => [
          ruleId.replace("no-mistakes/", "no-mistakes(") + ")",
          line,
          column,
          message,
        ])
        .sort(),
    );
    if (file.includes("invalid")) expect(eslint.length).toBeGreaterThan(0);
    else expect(eslint).toEqual([]);
    return { filename, eslint };
  });
  expect(new Set(cases.flatMap(({ eslint }) => eslint.map((item) => item.ruleId)))).toEqual(
    new Set(Object.keys(rules)),
  );
  await expect(snapshotDocument(cases)).toMatchFileSnapshot(
    "snapshots/playwright-ordinary-forms.snap",
  );
});
