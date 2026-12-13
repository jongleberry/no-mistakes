import { resolve } from "node:path";
import tsParser from "@typescript-eslint/parser";
import { expect, it } from "vitest";
import { snapshotDocument, snapshotSuite } from "./diagnostic-snapshot.mjs";
import { __dirname, fixture } from "./helpers.mjs";

const rule = "playwright-assert-after-navigation";
const fixtureRoot = resolve(__dirname, "../../../test-cases/eslint-snippets/fixture");

function spec(name) {
  const path = `${rule}/${name}.spec.ts`;
  return { code: fixture(path), filename: resolve(fixtureRoot, path) };
}

it("snapshots missing web-first assertions after navigation", async () => {
  await expect(
    snapshotDocument({
      ruleTester: snapshotSuite(
        rule,
        { ecmaVersion: 2024, sourceType: "module", parser: tsParser },
        {
          valid: [
            spec("aria-snapshot"),
            spec("suppressed"),
            spec("suppressed-file"),
            spec("external-valid"),
            spec("wrapped-step"),
            spec("wait-for-url"),
            spec("iframe"),
            spec("described-locator"),
            spec("composed-locator"),
            spec("optional-page-navigation-valid"),
            spec("static-frame-paths"),
            spec("selector-chain-frames-valid"),
          ],
          invalid: [
            spec("plain"),
            spec("frame-composition"),
            spec("mixed-frame-action"),
            spec("nested-frame-composition"),
            spec("uncertain-frames"),
            spec("aria-snapshot-missing"),
            spec("unawaited-wait-for-url"),
            spec("screenshot"),
            spec("optional-page-navigation"),
            spec("selector-chain-frames-invalid"),
          ],
        },
      ),
    }),
  ).toMatchFileSnapshot("snapshots/playwright-assert-after-navigation.snap");
});
