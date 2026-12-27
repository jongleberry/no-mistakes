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

it("preserves nested assertion counts and still fixes a separate test on both hosts", async () => {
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
      const lines = clean ? [] : helper ? [5] : [8, 14];
      for (const pass of [1, 2]) {
        const result = getLinter(directory).verifyAndFix(text, config, { filename: name });
        expect(result.messages.map((finding) => finding.line)).toEqual(lines);
        expect(result.fixed).toBe(!clean && !helper && pass === 1);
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
          getLinter(directory).verifyAndFix(text, retain, { filename: name }).output,
        ).toContain('expect(screen.getByText("Save")).toBeInTheDocument();');
      } else {
        expect(text).toContain('  screen.getByText("Lark");');
      }
    }
    await expect(snapshotDocument(cases)).toMatchFileSnapshot("snapshots/unfailable-count.snap");
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});
