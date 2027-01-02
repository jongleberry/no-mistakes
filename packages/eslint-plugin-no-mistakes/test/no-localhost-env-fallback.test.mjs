import { resolve } from "node:path";
import { expect, it } from "vitest";
import { fixture, lint, plugin, runOxlint, __dirname } from "./helpers.mjs";

const id = "no-localhost-env-fallback";
const rule = `no-mistakes/${id}`;
const source = fixture(`${id}/origins.ts`);
const names = ["PUBLIC_URL", "*_ORIGIN"];
const lines = [1, 2, 3, 7, 8, 9, 10, 11, 12, 29, 32];

it("reports only configured static loopback defaults in ESLint", async () => {
  const reports = lint(source, { [rule]: ["error", { names }] }, "origins.ts");
  expect(reports.map((m) => m.line)).toEqual(lines);
  expect(reports.every((m) => !m.fix)).toBe(true);
  expect(reports[0].suggestions[0].fix.text).toBe("(process.env.PUBLIC_URL)");
  expect(reports[4].suggestions[0].fix.text).toBe("base");
  await expect(
    JSON.stringify(
      reports.map(({ line, message }) => ({ line, message })),
      null,
      2,
    ) + "\n",
  ).toMatchFileSnapshot("snapshots/no-localhost-env-fallback.snap");
});

it("requires explicit names and supports custom guidance", () => {
  for (const config of Object.values(plugin.configs)) expect(config.rules[rule]).toBeUndefined();
  for (const setting of ["error", ["error", { names: [] }]])
    expect(lint(source, { [rule]: setting }, "origins.ts")).toEqual([]);
  expect(
    lint(
      source,
      {
        [rule]: [
          "error",
          { names: ["D*MISSING*HOST", "D*BASE*HOST"], message: "Check deployment" },
        ],
      },
      "origins.ts",
    ),
  ).toMatchObject([
    { line: 5, message: "Check deployment" },
    { line: 32, message: "Check deployment" },
  ]);
});

it("resolves the same bindings and defaults in oxlint", () => {
  const cwd = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", id);
  const result = runOxlint({ cwd, config: "oxlint.json", files: ["origins.ts"] });
  expect(
    result
      .forFile("origins.ts", id)
      .map((m) => m.labels[0].span.line)
      .sort((a, b) => a - b),
    result.stderr,
  ).toEqual(lines);
});

it("recognizes imported process bindings and skips local shadows", () => {
  const input = fixture(`${id}/imports.ts`);
  const reports = lint(input, { [rule]: ["error", { names }] }, "imports.ts");
  expect(reports.map((m) => m.line)).toEqual([6, 7, 8, 9]);
});

it.each(["for-of.ts", "for-in.ts"])("ignores destructuring in loop heads in %s", (file) => {
  const input = fixture(`${id}/${file}`);
  expect(lint(input, { [rule]: ["error", { names }] }, file)).toEqual([]);
});
