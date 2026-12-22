import { describe, expect, it } from "vitest";
import {
  compareSnippetWithOxlint,
  pluginFindings,
  snapshotDocument,
} from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const rule = "module-mock-preserve-exports";

describe("module-mock-preserve-helpers", () => {
  it("matches ESLint and Oxlint on same-file and configured imported preserving helpers", async () => {
    const sameFile = compareSnippetWithOxlint({
      rule,
      dir: rule,
      file: "helper-same-file.test.ts",
      config: ".oxlintrc.helpers.json",
    });
    expect(sameFile.oxlint.map(({ line, message }) => [line, message])).toEqual(
      sameFile.eslint.map(({ line, message }) => [line, message]),
    );
    expect(sameFile.eslint.map((finding) => finding.line)).toEqual([
      114, 115, 116, 117, 121, 122, 123, 124, 125, 126, 130, 131,
    ]);
    expect(sameFile.eslint.every((finding) => finding.messageId === "preserve")).toBe(true);

    const imported = compareSnippetWithOxlint({
      rule,
      dir: rule,
      file: "helper-imported.test.ts",
      config: ".oxlintrc.helpers.json",
      options: {
        preservingHelpers: [
          { source: "./icon-helpers", imported: "allIcons" },
          { source: "./default-icons", imported: "default" },
        ],
      },
    });
    expect(imported.oxlint.map(({ line, message }) => [line, message])).toEqual(
      imported.eslint.map(({ line, message }) => [line, message]),
    );
    expect(imported.eslint.map((finding) => finding.line)).toEqual([38, 39, 40, 41]);
    expect(imported.eslint.every((finding) => finding.messageId === "preserve")).toBe(true);

    await expect(
      snapshotDocument({ sameFile: sameFile.eslint, imported: imported.eslint }),
    ).toMatchFileSnapshot("snapshots/module-mock-preserve-helpers.snap");
  });

  it("rejects invalid preservingHelpers entries", () => {
    const source = fixture(`${rule}/helper-imported.test.ts`);
    for (const invalid of [
      { preservingHelpers: [{ source: "./icon-helpers" }] },
      { preservingHelpers: [{ imported: "allIcons" }] },
      { preservingHelpers: [{ source: "", imported: "allIcons" }] },
      { preservingHelpers: [{ source: "./icon-helpers", imported: "allIcons", extra: true }] },
    ]) {
      expect(() => pluginFindings(source, rule, invalid, "helper-imported.test.ts")).toThrow();
    }
  });
});
