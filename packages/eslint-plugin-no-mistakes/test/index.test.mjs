import { expect, it } from "vitest";
import { compareMarkedSnippets, snapshotDocument } from "./diagnostic-snapshot.mjs";

// Each folder holds ordinary code: a marked line for every report, next to its clean twin.
it.each([
  ["async-call-disposition", "notify.ts"],
  ["async-try-catch-return-await", "route.ts"],
  ["no-eager-promise-fanout", "send.ts"],
  ["pagination-no-exact-limit-has-next", "users.ts"],
  ["playwright-assert-after-navigation", "retried.spec.ts"],
  ["playwright-assertion-timeout-cap", "doubled.spec.ts"],
  ["playwright-assertion-timeout-cap", "e2e/configure.spec.ts"],
  ["playwright-assertion-timeout-cap", "orders.spec.ts"],
  ["playwright-no-hoisted-unique-token", "seed.spec.ts"],
  ["playwright-require-exported-component-attribute", "cards.tsx"],
  ["playwright-require-exported-component-attribute", "default-memo.tsx"],
  ["playwright-require-exported-component-attribute", "default-options.tsx"],
  ["playwright-require-exported-component-attribute", "default-memo-tagged.tsx"],
  ["playwright-require-interaction", "retried.spec.ts"],
  ["playwright-require-interactive-test-id", "sign-in.tsx"],
  ["test-no-delayed-rejects", "load.test.ts"],
])(
  "%s judges ordinary forms in %s",
  async (rule, file) => {
    const cases = compareMarkedSnippets({ rule, dir: `${rule}/ordinary-forms`, files: [file] });
    for (const { expected, reported } of cases) expect(reported).toEqual(expected);
    await expect(snapshotDocument(cases)).toMatchFileSnapshot(
      `snapshots/ordinary-forms/${rule}/${file}.snap`,
    );
  },
  30_000,
);
