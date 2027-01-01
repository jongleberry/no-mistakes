import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import parser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { __dirname, getLinter, oxlintBin, plugin } from "./helpers.mjs";
import { eslintFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";

const rule = "test-no-unfailable-assertion";
const directory = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", rule);
const config = {
  files: ["**/*.ts"],
  languageOptions: { parser },
  plugins: { "no-mistakes": plugin },
  rules: { [`no-mistakes/${rule}`]: "error" },
};

function fixWithOxlint(file) {
  try {
    execFileSync(
      process.execPath,
      [oxlintBin, "--fix", "--format", "json", "--config", join(directory, ".oxlintrc.json"), file],
      { stdio: "pipe" },
    );
    return [];
  } catch (error) {
    if (error.status !== 1) throw error;
    return JSON.parse(error.stdout).diagnostics.map((finding) => finding.labels[0].span.line);
  }
}

it("preserves nested assertion counts and suggests removal in a separate test on both hosts", async () => {
  const cases = [];
  const scratch = mkdtempSync(join(tmpdir(), "finch-count-"));
  try {
    for (const name of [
      "count-block.test.ts",
      "count-block-clean.test.ts",
      "helper.test.ts",
      "helper-any.test.ts",
    ]) {
      const file = join(scratch, name);
      copyFileSync(join(directory, name), file);
      let text = readFileSync(file, "utf8");
      const clean = name.includes("clean");
      const helper = name.startsWith("helper");
      const lines = clean ? [] : helper ? [5] : [8, 14, 19];
      for (const pass of [1, 2]) {
        const result = getLinter(directory).verifyAndFix(text, config, { filename: name });
        expect(result.messages.map((finding) => finding.line)).toEqual(lines);
        expect(result.output).toBe(text);
        expect(result.messages.filter((m) => m.suggestions).map((m) => m.line)).toEqual(
          clean || helper ? [] : [19],
        );
        expect(fixWithOxlint(file).sort((a, b) => a - b)).toEqual(lines);
        expect(readFileSync(file, "utf8")).toBe(result.output);
        if (pass === 1) {
          cases.push({
            name,
            findings: eslintFindings(result.messages, name),
            output: result.output,
          });
        }
        text = result.output;
      }
      if (helper) {
        expect(text).toBe(readFileSync(join(directory, name), "utf8"));
        const retain = {
          ...config,
          rules: { [`no-mistakes/${rule}`]: ["error", { jestDomSetup: true }] },
        };
        expect(
          getLinter(directory).verify(text, retain, { filename: name })[0].suggestions[0].fix.text,
        ).toContain(".toBeInTheDocument()");
      }
    }
    await expect(snapshotDocument(cases)).toMatchFileSnapshot("snapshots/unfailable-count.snap");
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

it("keeps helper assertions and suggests removal only in uncounted callbacks", async () => {
  const name = "helper-forms.test.ts";
  const text = readFileSync(join(directory, name), "utf8");
  const lines = [5, 8, 12, 15, 18, 23, 27, 31, 47, 50, 53];
  const linter = getLinter(directory);
  const findings = linter.verify(text, config, { filename: name });
  expect(findings.map((m) => m.line)).toEqual([...lines, 57, 59, 62, 67]);
  expect(findings.every((m) => m.messageId === "throwing-query")).toBe(true);
  const result = linter.verifyAndFix(text, config, { filename: name });
  expect(result.output).toBe(text);
  expect(result.messages.filter((m) => !m.suggestions).map((m) => m.line)).toEqual(lines);
  const scratch = mkdtempSync(join(tmpdir(), "helper-forms-"));
  try {
    const file = join(scratch, name);
    copyFileSync(join(directory, name), file);
    expect(fixWithOxlint(file).sort((a, b) => a - b)).toEqual([...lines, 57, 59, 62, 67]);
    expect(readFileSync(file, "utf8")).toBe(result.output);
    await expect(result.output).toMatchFileSnapshot("snapshots/helper-forms.snap");
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

it("suggests removing assertions in runner callbacks and array-literal forEach only", async () => {
  const name = "callbacks.test.ts";
  const file = join(directory, name);
  const result = getLinter(directory).verifyAndFix(readFileSync(file, "utf8"), config, {
    filename: name,
  });
  expect(result.messages.filter((m) => !m.suggestions).map((finding) => finding.line)).toEqual([
    6, 8, 11,
  ]);
  const scratch = mkdtempSync(join(tmpdir(), "callbacks-"));
  try {
    const copy = join(scratch, name);
    copyFileSync(file, copy);
    expect(fixWithOxlint(copy).sort((a, b) => a - b)).toEqual([3, 4, 6, 8, 9, 11, 12]);
    expect(readFileSync(copy, "utf8")).toBe(result.output);
    await expect(result.output).toMatchFileSnapshot("snapshots/unfailable-callbacks.snap");
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});
