# `vitest-project-policy`

## Why and when

Keep explicitly declared Vitest projects consistent without importing live config
or making a test scan the checkout. This opt-in rule reads TypeScript/JavaScript
config source and checks literal properties of each `test.projects[]` entry,
plus literal `test.exclude` arrays when `requiredExcludeGlobs` is set.
It never executes config. Only `config` and the configured `helpers` are inputs;
it does not discover additional config files, expand project globs, or scan tests.

## What it catches

The rule checks required scalar values, forbidden declarations, paired property
presence, and corresponding values across the explicitly declared projects.
Optional `requiredExcludeGlobs` checks literal `test.exclude` arrays for
configured strings. Optional `declared` policies also reject literal values or
literal kinds anywhere in object literals in the configured sources, without
resolving projects.

## Valid example

```ts
// vitest.config.ts
import { defineConfig } from 'vitest/config';
export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', isolate: true, fileParallelism: false, maxWorkers: 1 } },
      { test: { name: 'integration', isolate: true, fileParallelism: false, maxWorkers: 1 } },
    ],
  },
});
```

## Counterexample

The second project omits one member of the configured pair:

```ts
// vitest.config.ts
import { defineConfig } from 'vitest/config';
export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', isolate: true, fileParallelism: false, maxWorkers: 1 } },
      { test: { name: 'integration', isolate: true, fileParallelism: false } },
    ],
  },
});
```

## Related rules

[`vitest-project-mapping`](vitest-project-mapping.md) checks declared project
coverage. [`vitest-ci-path-coverage`](vitest-ci-path-coverage.md) checks CI path
selection. [`test-no-live-repository-scan`](test-no-live-repository-scan.md)
keeps tests from scanning live checkout inputs; this rule can replace a test
that imports config solely to enforce a static project property policy.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/vitest-project-policy.md).
