import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { it } from "vitest";
import { fixture, lint, plugin } from "./helpers.mjs";

const launcher = "gh-api-argument-safety";
const external = "postgres-no-external-call-while-holding-client";

it("skips whole-file visitors and token access on unrelated source", () => {
  const sourceCode = {
    text: readFileSync(new URL("./fixtures/lint-rule-cost.ts.txt", import.meta.url), "utf8"),
    get ast() {
      throw new Error("Unexpected token access without a directive marker");
    },
  };
  const context = { sourceCode, options: [] };
  assert.deepEqual(plugin.rules[launcher].create(context), {});
  assert.deepEqual(plugin.rules[external].create(context), {});
  plugin.rules["no-delete-property"].create(context);
});

it("keeps escaped launchers and computed checkout names", () => {
  const code = readFileSync(
    new URL("./fixtures/launcher-and-checkout.mjs.txt", import.meta.url),
    "utf8",
  );
  const messages = lint(code, {
    [`no-mistakes/${launcher}`]: "error",
    [`no-mistakes/${external}`]: "error",
  });
  assert.deepEqual(
    messages.map(({ messageId, line }) => [messageId, line]),
    [
      ["endpointQuery", 4],
      ["externalCall", 7],
    ],
  );
});

it("keeps implicit default factory imports and configured checkout helpers", () => {
  const code = readFileSync(
    new URL("./fixtures/implicit-factory.mjs.txt", import.meta.url),
    "utf8",
  );
  const rules = {
    [`no-mistakes/${external}`]: [
      "error",
      {
        transactionFactories: [{ module: "db", export: "default" }],
        checkoutHelpers: ["borrowClient"],
      },
    ],
  };
  assert.deepEqual(
    lint(code, rules).map((m) => m.messageId),
    ["externalCall"],
  );
  const checkout = fixture(`${external}/checkout-helper-imported-pool.ts`);
  assert.deepEqual(
    lint(
      checkout,
      { [`no-mistakes/${external}`]: ["error", { checkoutHelpers: ["borrowClient"] }] },
      "checkout.ts",
    ).map((m) => m.messageId),
    ["externalCall"],
  );
});
