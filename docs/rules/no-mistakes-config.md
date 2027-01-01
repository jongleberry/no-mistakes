# `no-mistakes-config`

## Why and when

Enable this rule in every configured repository: stale paths and ineffective
globs otherwise make a policy appear active while silently selecting nothing.

## What it catches

It validates configuration path references, scoped project globs, full-suite
trigger paths, empty ignore/exclude patterns, `limit` plus `direct` groups,
and configured `checks.commands` route expectations. Findings for invalid paths,
empty globs, and route mismatches point to the offending configuration entry's
source line. Route verification evaluates `checks.commands` `include`,
`exclude`, `always`, `supersedes`, and direct `entrypoints` globs against
tracked files without building a module graph. Invalid glob syntax remains a
fatal configuration error; it includes the selected config filename, source
line, field path, and rule ID when the entry belongs to a named rule
application.

Vitest, Jest, Bun and Playwright can discover configs across packages. A
`configs` glob such as `packages/*/vitest.config.ts` can match several files
or none yet. A complete check warns when it matches nothing, so adding a
package later does not require disabling the rule. A missing literal config
file still produces a finding. An invalid runner glob such as
`jest.config.[js` stops every complete check, even when this rule is disabled.
Otherwise a syntax error could silently leave a runner without any configs.

The `roots` options for `rust-max-lines-per-file`, `rust-no-inline-allows`, and
`rust-no-inline-tests` are checked as literal paths against the tracked tree.
Both repository-relative and absolute paths use the Rust rules' path
normalization.

`playwright-test-flow` also reads `tests.playwright.navigationHelpers`.
It follows readable implementations first. Otherwise a declared call counts
as one navigation on its single tracked page. Missing evidence of confirmation
or interaction leaves the flow incomplete.

`tests.playwright.navigationHelpers` accepts bare or dotted callee names
with an optional zero-based destination argument index (`name[index]`).
Entries such as `navigateTo`, `navigation.navigateTo` and `navigation.navigateTo[1]`
do not require corresponding files.

## Valid example

The project root below exists in the example tree.

```ts
// web/index.ts
export const appName = 'web';
```

## Counterexample

The configured project root does not exist, so the rule reports
`apps/missing` at the `root` entry's source line.

## Related rules

[`config-path-references`](config-path-references.md) checks other structured
config paths; [`structured-config-policy`](structured-config-policy.md) checks
their shape.

Lints the loaded `.no-mistakes.yml` against tracked files: schema path
fields must exist, project `include`/`exclude` globs are resolved relative to
their project root, positive full-suite trigger paths must match,
ignore/exclude globs must match something, and an
environment-level `limit` must not share a budget with a `direct` group
(issue #9440).

Counterexample: `projects.web.root` points at a directory that is not in
the tree, `projects.web.include` points outside the project root, a positive
full-suite trigger path is missing, an `exclude` glob matches nothing, or
`prePush` sets `limit`
while also listing a `direct` group.

```yaml
projects:
  web:
    root: apps/missing
testPlan:
  vitest:
    environments:
      prePush:
        limit:
          files: 10
        exclude: ["gone/**"]
        groups:
          - type: direct
```

```yaml
projects:
  web:
    root: web
testPlan:
  vitest:
    environments:
      prePush:
        groups:
          - type: direct
          - type: dependencies
            limit:
              files: 10
```

## Limitations

Write the fields of each project directly. The loader rejects YAML merge keys
(`<<: *anchor`) in project mappings and unknown top-level key holders such as
`shared`. You can use YAML aliases on declared fields.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-mistakes-config.md).
