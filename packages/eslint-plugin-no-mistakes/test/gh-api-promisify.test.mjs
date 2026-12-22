import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { describe, it } from "vitest";
import { fixture, lint, __dirname } from "./helpers.mjs";

const id = "gh-api-argument-safety";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture", id);

describe("gh-api-argument-safety promisify, execa, and const arrays", () => {
  it("reports unsafe calls through promisified execFile/spawn, execa, and unmutated const arrays", () => {
    const messages = lint(
      fixture(`${id}/wrappers-promisify-execa.mjs`),
      { [`no-mistakes/${id}`]: ["error", {}] },
      resolve(fixtureRoot, "wrappers-promisify-execa.mjs"),
    );
    assert.deepEqual(
      messages.map((m) => [m.line, m.messageId]),
      [
        [11, "endpointQuery"],
        [12, "missingMethod"],
        [13, "endpointQuery"],
        [14, "missingMethod"],
        [15, "missingMethod"],
        [16, "endpointQuery"],
        [17, "missingMethod"],
        [19, "endpointQuery"],
        [23, "missingMethod"],
        [24, "missingMethod"],
      ],
    );
  });

  it("preserves oxlint parity for promisify, execa, and const arrays", () => {
    const result = spawnSync(
      process.execPath,
      [
        resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
        "--config",
        resolve(fixtureRoot, ".oxlintrc.json"),
        "--format",
        "json",
        resolve(fixtureRoot, "wrappers-promisify-execa.mjs"),
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 1, result.stderr);
    const diagnostics = JSON.parse(result.stdout).diagnostics.filter((d) => d.code.includes(id));
    assert.equal(diagnostics.length, 10);
  });

  it("handles every SHORT_VALUE_FLAGS flag in all three spellings with oxlint parity", () => {
    const file = resolve(fixtureRoot, "short-flag-spellings.mjs");
    const messages = lint(
      fixture(`${id}/short-flag-spellings.mjs`),
      { [`no-mistakes/${id}`]: ["error", {}] },
      file,
    );
    const expected = [
      [7, "missingMethod"],
      [8, "missingMethod"],
      [9, "missingMethod"],
      [10, "missingMethod"],
      [11, "missingMethod"],
      [12, "missingMethod"],
      [13, "missingMethod"],
      [14, "missingMethod"],
      [15, "missingMethod"],
      [16, "missingMethod"],
      [17, "missingMethod"],
      [18, "missingMethod"],
      [20, "missingMethod"],
      [21, "missingMethod"],
    ];
    assert.deepEqual(
      messages.map((m) => [m.line, m.messageId]),
      expected,
    );

    const result = spawnSync(
      process.execPath,
      [
        resolve(__dirname, "../../../node_modules/oxlint/bin/oxlint"),
        "--config",
        resolve(fixtureRoot, ".oxlintrc.json"),
        "--format",
        "json",
        file,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 1, result.stderr);
    const diagnostics = JSON.parse(result.stdout).diagnostics.filter((d) => d.code.includes(id));
    assert.equal(diagnostics.length, expected.length);
  });
});
