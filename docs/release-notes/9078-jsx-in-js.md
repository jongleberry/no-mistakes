---
section: breaking
---

### JSX in `.js`, `.mjs` and `.cjs` files is read by the other commands and checks

Such a file was a parse error before. Many commands left it and its links out
without a word. Files without JSX give the same results as before.

**Commands with other results for such a file:**

- **Links, callers and tests:** `dependencies`, `dependents`, `related`,
  `importers`, `import-usages`, `flow`, `rsc-callers`, `effects`,
  `impacted-checks`, `tests plan`, `tests impact` and `tests why` follow it. They
  can list files and select tests that they missed.
- **Its content:** `string-literals` and `static-call-properties` read it and no
  longer list it in `incompleteFiles`. `sql-relations`, `dynamodb analyze`,
  `queues edges`, `queues related`, `server routes`, `server edges`,
  `server related` and `server contracts` report what it holds.
- **Exit 0 where it was 2:** `symbols`, `exports-of`, `call-sites` and
  `registry-extension` for such a file. `playwright edges`, `playwright related`
  and `playwright tests`, when one is under the selector roots or behind a route.
- **Exit 0 or 1 where it was 2:** `dead-exports`, `resolve-check` and
  `playwright check`. They now give their result for the file.
- **Exit 1 where it was 0:** `queues check` can report a problem in it.

The Node calls for these commands change in the same way.

**`check` can go from exit 0 to 1.** A check that you use can report code in such a
file for the first time, and one that was incomplete because of the file now
finishes. These read it now:

- **Code and tests:** `complexity`, `coverage-patch`,
  `coverage-producer-assertion-owner`, `crap`, `csp-allowed-origins`,
  `duplication`, `dynamodb-access-safety`, `entrypoint-effect-barrier`,
  `finite-set-consistency`, `forbidden-calls`, `forbidden-dependencies`,
  `forbidden-lint-suppressions`, `github-actions-env-policy`,
  `lint-rule-enforcement`, `no-cross-package-relative-imports`,
  `no-raw-ephemeral-port`, `production-dependency-declarations`,
  `production-exports-only-used-by-tests`, `require-storybook-stories`,
  `required-companion-imports`, `required-entrypoint-reachability`,
  `server-route-client-boundary`, `test-correspondence`,
  `test-fixture-size-cap`, `test-no-duplicate-bodies`,
  `test-no-live-repository-scan`, `test-no-retries`,
  `test-no-unmocked-dynamic-imports`, `unconstructed-error-class`,
  `unique-exports`, `vite-optimize-deps-nested-imports`,
  `vitest-default-excludes` and `vitest-project-policy`.
- **Next.js and Playwright:** `nextjs-no-api-routes`, `nextjs-no-caching`,
  `nextjs-no-interrupt-below-loading`, `nextjs-redirect-destinations`,
  `playwright-coverage`, `playwright-no-serial`,
  `playwright-prefer-test-id-locators`, `playwright-test-flow`,
  `playwright-unique-html-ids` and `playwright-unique-test-ids`.
- **Queues:** `no-single-enqueue-in-loop`, `query-reached-per-item`,
  `queue-no-enqueue-in-transaction` and `queue-rate-limit-error-delay`.
- **PostgreSQL:** `postgres-bounded-statements`, `postgres-catalog-counts`,
  `postgres-conflict-ordering`, `postgres-explain-write-rollback`,
  `postgres-explicit-columns`, `postgres-generated-column-predicates`,
  `postgres-grouping-not-aggregation`, `postgres-held-client-imported-calls`,
  `postgres-idempotent-insert`, `postgres-json-relation-ids`,
  `postgres-lock-inventory`, `postgres-lock-ordering`, `postgres-lock-reason`,
  `postgres-lock-written-rows-only`, `postgres-no-duplicate-keyed-lookups`,
  `postgres-no-generated-column-writes`, `postgres-no-mutable-sql-registry`,
  `postgres-no-offset`, `postgres-no-test-state-mutation`,
  `postgres-no-transformed-uuid-predicates`,
  `postgres-no-unbounded-sql-identifier`, `postgres-require-query-annotation`,
  `postgres-required-predicates`, `postgres-sql-fragment-escape`,
  `postgres-sql-shape-policy` and `postgres-sql-statement-policy`.
- **Comments and allow entries:** `invalid-disable-directive`,
  `unused-disable-directive` and `unused-allow-entry` judge the ones for such a
  file.

**What goes away:** the messages that such a file could not be parsed or analyzed,
and findings that were wrong because it was not read. For example, an export that
only such a file imports is no longer reported as unused in production. With
`baselineRatchet`, dropped entries are stale and the check exits 1 until you run it
with `--write-baseline`.

**Not changed:** `react-no-nested-buttons-and-links` and
`playwright-consistent-component-attribute` still read only `.jsx` and `.tsx`
files. `require-storybook-stories` reads `.js` stories now, but still asks for a
story only for components in `.jsx` and `.tsx` files.
