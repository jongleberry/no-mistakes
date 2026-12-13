# Unreleased changes

## Checks that can start reporting

- [Forbidden dependencies](rules/forbidden-dependencies.md#resource-reads-during-class-definition)
  can now report literal file reads in computed field keys and field decorator
  expressions. The shared graph previously treated these reads on ordinary
  instance fields as constructor work. In the
  [saved example](../test-cases/rules/forbidden-dependencies/definition-time/fields.ts),
  the unconstructed class used to produce no finding. It now adds a `resource`
  edge to `key.json` and one finding. The initializer still adds no edge to
  `value.json`.
- [Forwarded globs](rules/test-no-live-repository-scan.md#new-advisories-for-forwarded-globs)
  now produce unresolved-root advisories when a runtime child or unsafe
  suffix can escape an owned temporary directory. These can fail a baseline
  ratchet even if the test files have not changed.
- [Queue calls in transactions](rules/queue-no-enqueue-in-transaction.md#when-an-override-can-return-a-queue)
  previously treated as local can now report `unanalyzable` when an override
  may return a queue. The same receiver analysis exposes
  [new per-item query paths](rules/query-reached-per-item.md#newly-reachable-calls).
- [Playwright plans](cli/tests-plan.md#playwright-root-overrides) now warn
  when a computed root key or conditional spread can override project
  selection. Strict plans fail instead of returning an incomplete selection.
- [Playwright reports](cli/playwright.md) now warn when an opaque spread
  or an accessor can change `testMatch` or `testIgnore`. Files that might
  match remain candidates until the matcher is known.

## Migration notes

- [Pooled patch coverage](rules/coverage-patch.md#upgrading-to-pooled-coverage)
  can make a suppression unnecessary. Four covered lines and one uncovered
  line meet an 80% pooled threshold. Delete the unused directive if the audit
  flags it, even if the per-file check previously needed it.
- [Migration replay](cli/check.md#postgresql-schema-supplements) can leave
  a domain cast unresolved after an unqualified call that could invoke an
  overload. Use the `pg_catalog.` qualifier for intended built-ins.
