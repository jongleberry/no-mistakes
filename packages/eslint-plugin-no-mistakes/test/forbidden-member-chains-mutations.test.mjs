import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { check, fixtureRoot, oxlintFiles } from "./forbidden-member-chains-helpers.mjs";

const mutationsConfig = JSON.parse(
  readFileSync(resolve(fixtureRoot, ".oxlintrc.mutations.json"), "utf8"),
);
const mutationsOptions = mutationsConfig.rules["no-mistakes/forbidden-member-chains"][1];

const wildcardConfig = JSON.parse(
  readFileSync(resolve(fixtureRoot, ".oxlintrc.wildcard-uncertain.json"), "utf8"),
);
const wildcardOptions = wildcardConfig.rules["no-mistakes/forbidden-member-chains"][1];

describe("forbidden-member-chains mutation mode and wildcard uncertain narrowing", () => {
  it("reports mutations and allows reads in mode: mutation", async () => {
    const valid = check("mutations-valid.ts", mutationsOptions);
    assert.deepEqual(valid, []);

    const invalid = check("mutations-invalid.ts", mutationsOptions);
    assert.ok(invalid.length > 0);
    await expect(
      invalid.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/forbidden-member-chains-mutations.snap");
  });

  it("matches oxlint jsPlugins on mutation fixtures", () => {
    const files = ["mutations-invalid.ts", "mutations-valid.ts"];
    const oxlint = oxlintFiles(files, ".oxlintrc.mutations.json");
    for (const file of files) {
      const eslint = check(file, mutationsOptions);
      assert.deepEqual(
        oxlint.get(file).map((d) => [d.labels?.[0]?.span?.line, d.message]),
        eslint.map((m) => [m.line, m.message]),
        file,
      );
    }
  });

  it("narrows wildcard uncertain matches to chains with at least one matched segment (#8513)", async () => {
    const findings = check("wildcard-uncertain.ts", wildcardOptions);
    await expect(
      findings.map((m) => `${m.line}:${m.messageId}: ${m.message}`).join("\n") + "\n",
    ).toMatchFileSnapshot("snapshots/forbidden-member-chains-wildcard-uncertain.snap");

    const oxlint = oxlintFiles(["wildcard-uncertain.ts"], ".oxlintrc.wildcard-uncertain.json");
    assert.deepEqual(
      oxlint.get("wildcard-uncertain.ts").map((d) => [d.labels?.[0]?.span?.line, d.message]),
      findings.map((m) => [m.line, m.message]),
    );
  });

  it("supports mode: all explicitly and matches default behavior", () => {
    const chain = { path: "process.env", message: "No env." };
    const explicit = check("mutations-valid.ts", { chains: [{ ...chain, mode: "all" }] });
    assert.ok(explicit.length > 0);
    assert.deepEqual(explicit, check("mutations-valid.ts", { chains: [chain] }));
  });

  it("runs both destructuring and mutation handlers when both modes are configured together", () => {
    const mixedConfig = JSON.parse(
      readFileSync(resolve(fixtureRoot, ".oxlintrc.mixed-modes.json"), "utf8"),
    );
    const mixedOptions = mixedConfig.rules["no-mistakes/forbidden-member-chains"][1];
    const [allChain, mutationChain] = mixedOptions.chains;
    const together = check("mixed-modes.ts", mixedOptions);
    const aloneAll = check("mixed-modes.ts", { chains: [allChain] });
    const aloneMutation = check("mixed-modes.ts", { chains: [mutationChain] });
    const fmt = (items) =>
      items.map((m) => `${m.line}:${m.column}:${m.messageId}:${m.message}`).toSorted();
    assert.deepEqual(fmt(together), fmt([...aloneAll, ...aloneMutation]));
    assert.equal(
      aloneAll.some((m) => m.line === 7),
      true,
    );
    assert.equal(
      aloneMutation.some((m) => m.line === 12),
      true,
    );
    const oxlint = oxlintFiles(["mixed-modes.ts"], ".oxlintrc.mixed-modes.json");
    assert.deepEqual(
      oxlint.get("mixed-modes.ts").map((d) => [d.labels?.[0]?.span?.line, d.message]),
      together.map((m) => [m.line, m.message]),
    );
  });
});
