# Rule Applications

Both `coverage-patch` and `crap` accept `lcovProviders` on a rule application.
The mapping identifies the producer of each selected report. Applications
without it keep the union of measured lines across all reports.
`coverage-patch` also accepts `lcovProviderMode` (`preserve-hits` by default,
or `executable-lines`) to control whether Bun specifier re-export lines leave
the changed-line ratio.

A project-scoped [`test-no-retries`](../rules/test-no-retries.md) application
checks Bun defaults only where selected tests inherit them. A sibling package
with a different retry budget can use a separate application.

Use `repository` to run a rule across the repository. Use `rule` with
`projects` to limit it to selected projects. Each list entry stands on its
own, so the same rule can have different options in different places.

```yaml
rules:
  - repository: github-actions-pinned-hash
  - rule: unique-exports
    projects: [web]
```

The first entry is equivalent to `rule: github-actions-pinned-hash` with
`scope: repository`. Existing configurations keep their meaning.

Package manifest policy can be repository-wide or split by project. A
repository application of
[`package-json-no-exact-versions`](../rules/package-json-no-exact-versions.md)
keeps ordinary dependencies ranged while its per-manifest exceptions let a
platform package stay exactly aligned with its parent package.

When a directory disappears, an application can keep excluding files that no
longer exist. A complete inventory lets the checker flag those stale exclusions
even when the rule itself finds no violations.

A rule that checks nothing looks the same as a rule that found nothing. So a
misspelled option stops the run, and so does an entry that has no target or
names test projects its rule never reads. A test project name that no
configuration declares gives a warning, because a runner config that cannot be
read may still declare it.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md)

## PostgreSQL predicate indexes

[`postgres-indexed-predicates`](../rules/postgres-indexed-predicates.md)
A required nonempty `tables` list scopes the check to tables where scans are costly.

## Named test projects

`integration-test-no-mocks` and `test-no-unmocked-dynamic-imports` resolve
Bun, Vitest and Playwright project names within each runner. A Bun selector
can therefore target a project named `unit` without selecting the Vitest
project named `unit`. A complete inventory also exposes empty selections
for Bun and Vitest projects with explicit file patterns.
