import { describe, expect, it } from "vitest";
import { compareSnippetWithOxlint, snapshotDocument } from "./diagnostic-snapshot.mjs";

const rule = "server-require-nullable-fetch-wrapper";

describe("nullable-fetch-wrapper-cache", () => {
  it("follows exported functions passed to React cache identically in ESLint and Oxlint", async () => {
    const reactCache = compareSnippetWithOxlint({
      rule,
      dir: rule,
      file: "react-cache.ts",
      config: ".oxlintrc.react-cache.json",
      options: {
        getterCalleePatterns: ["^api\\.get$"],
        nullableReturnTypeNames: ["MaybeItem"],
        requiredWrapperCallee: "nullableEntity",
      },
    });
    expect(reactCache.oxlint.map(({ line, message }) => [line, message])).toEqual(
      reactCache.eslint.map(({ line, message }) => [line, message]),
    );
    expect(reactCache.eslint.map((finding) => finding.line)).toEqual([
      21, 22, 23, 25, 27, 28, 30, 33, 36, 39, 43, 46, 48, 49, 51, 52, 53,
    ]);
    expect(reactCache.eslint.every((finding) => finding.messageId === "wrapper")).toBe(true);
    await expect(snapshotDocument(reactCache.eslint)).toMatchFileSnapshot(
      "snapshots/nullable-fetch-wrapper-cache.snap",
    );
  });
});
