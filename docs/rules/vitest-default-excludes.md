# `vitest-default-excludes`

## Why and when

Declaring `test.exclude` replaces Vitest's default test-discovery exclusions.
An array that drops those defaults can cause Vitest to scan dependency trees or
Git metadata. Enable this rule to catch that change in a selected config or
shared config factory modules without running Vitest.

## What it catches

In the file named by `config`, use an ECMAScript module with a literal object
as its default export, either directly or as the argument to `defineConfig` or
`defineProject`. The wrapper must be a named value import from `vitest/config`.
Renamed imports are supported. Inline entries in `test.projects` can use the
same literal object and wrapper forms. A later spread after `projects` or
the root `test` keeps the inline projects unless it replaces that property.
A new `test` object replaces the whole previous object, including its projects.
If the spread is unreadable, only projects whose known lists lack a required
glob receive an `unanalyzable` result.

In modules matched by `files`, the rule checks every `test`-shaped object
literal (an object literal with a `test` property whose value is an object
literal holding `exclude`), including objects returned by config factory
functions or passed to wrappers. A factory can also return `{ ...project }`
when a readable spread supplies `test`. A spread without `test` creates no
project on its own. If a file is both named by `config` and
matched by `files`, the rule checks local literals once and keeps inline
projects supplied by relative imports in the default export.

In both modes, the rule checks explicit `test.exclude` arrays. Leaving
`exclude` unset preserves Vitest's defaults. A spread can use a literal string
array, a local `const` initialized to one, or a named import of an
`export const` literal array from a relative module in the prepared file
inventory. Renamed imports and `as const` array initializers work too. The
rule follows lexical bindings and rejects arrays that are mutated or passed
around in the declaring or importing module. Spreading a string array into
a call or constructor passes the strings and keeps the array readable.
The recognized
`configDefaults.exclude` spread satisfies all configured `requiredGlobs`,
including custom entries; no additional strings are needed. Recognition is
syntactic and required glob matching is exact-string: a handwritten string is
checked as written. For example, Vitest's combined default pattern
`**/.{idea,git,cache,output,temp}/**` does not satisfy the separate required
string `**/.git/**`.

Object spreads follow JavaScript property order. For example, with
`const budget = { testTimeout: 5000 }`, the rule still checks
`{ test: { exclude: [], ...budget } }`. A spread that supplies `exclude`
replaces the entire list. A project spread that supplies `test` replaces
the entire test object. The rule reads inline objects, local `const` objects,
and named imports of `export const` objects from relative modules. If a
later spread could replace either property and cannot be read, the rule
reports `unanalyzable` only when the known list lacks a required glob.
A later explicit value takes precedence over that uncertainty.

A shallow copy shares nested arrays with the original object. For example,
after `const copy = { ...base }`, a call to `copy.exclude.push(...globs)`
can change `base.exclude`. The same applies to `copy().exclude.push(...globs)`
when a locally used function returns `{ ...base }`. The rule treats `base` as unreadable in that case.
It still follows shared settings spread into multiple test objects. Without
a known list, an unreadable spread alone produces no finding.

In `config` mode, the rule skips callback configs, CommonJS exports,
re-exported or indirect root bindings, external project config files,
`mergeConfig`, `defineConfig` imported from `vite`, and Vitest workspace files.
In both modes, it skips coverage exclusions, unrelated properties named
`exclude`, properties followed by a dynamic key, arrays with unknown
entries and no spread, and conditional or call-based `exclude` values. An
array with a spread that cannot be resolved reports an `unanalyzable` finding
on the `exclude` property when a required glob is still missing from the known entries. Rewrite the spread as a literal string array or
reference a statically known const array. Package imports, re-exports, and
runtime expressions in spreads are unanalyzable. The rule follows relative
imports one module deep. A `var` spread inside an imported list remains
unknown even if the importing config enforces `no-var`.

## Counterexample

Default-exported config:

```ts
// vitest.config.ts
import { defineConfig } from 'vitest/config';

const extra = ['**/generated/**'];
export default defineConfig({
  test: { exclude: ['**/node_modules/**', ...extra] },
});
```

Shared config factory matched by `options.files`:

```ts
// config/vitest-factory.ts
export function createVitestConfig() {
  return {
    test: { exclude: ['custom/**'] },
  };
}
```

Missing-glob findings point to the winning `exclude` property or to the
spread that imports it.

## Valid example

Default-exported config:

```ts
// vitest.config.ts
import { configDefaults as defaults, defineConfig } from 'vitest/config';

export default defineConfig({
  test: { exclude: [...defaults.exclude] },
});
```

Shared config factory matched by `options.files`:

```ts
// config/vitest-factory.ts
import { configDefaults } from 'vitest/config';

export function createVitestConfig() {
  return {
    test: { exclude: [...configDefaults.exclude, 'custom/**'] },
  };
}
```

## Related rules

Use the broader Vitest project policy to enforce literal project settings or
compare settings across projects. [`vitest-project-policy`](vitest-project-policy.md)

Use project mapping to check that each Vitest test belongs to exactly one
configured project. [`vitest-project-mapping`](vitest-project-mapping.md)

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/vitest-default-excludes.md).
