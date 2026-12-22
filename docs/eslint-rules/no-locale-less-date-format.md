# `no-mistakes/no-locale-less-date-format`

## Why

Implicit locale selection can render different text on the server and in the
browser, causing hydration mismatches. Choose the application's locale
explicitly. For dates, choose a consistent `timeZone` as well when the server
and browser must render identical text; this rule checks the locale argument,
not time-zone options.

## Disallowed

```ts
const date = new Date();
date.toLocaleString();
date.toLocaleDateString(undefined, { timeZone: "UTC" });
date.toLocaleTimeString(void 0);
```

## Allowed

```ts
const date = new Date();
date.toLocaleString("en-GB", { timeZone: "UTC" });
date.toLocaleDateString(["en-GB", "en"]);
formatDate(date);
```

## Limits

Direct helper calls such as `formatDate(date)` are never checked, even if the
helper name matches a configured method. Optional calls, static string and
expression-free template member keys, and same-file `const` aliases of those
keys are checked. Constructor entries match direct references such as
`Intl.DateTimeFormat` and same-file `const` aliases of those references.
TypeScript assertions on the aliases are transparent. Dynamic method keys,
qualified namespaces such as `globalThis.Intl`, detached instance methods, and
indirect `.call`/`.apply` invocations are outside the rule.
A spread first argument, a dynamic computed member on a configured constructor
namespace, and references in dynamic `with` or non-strict direct `eval` scopes
stay unknown under the default `unknownValues: "ignore"` and report findings
when `unknownValues: "finding"` is enabled. Aliases and other dynamic locale
expressions are accepted; the rule does not prove their runtime value or validate
locale tags. A binding named `undefined` is resolved in its lexical scope rather
than assumed to be the global value; free unresolved `undefined` and configured
global constructor references (including under Oxlint `env` configurations that
omit declared builtin globals) are treated as globals. No TypeScript program
is required.

## Related rules

- [`restricted-api-usage`](restricted-api-usage.md) constrains project-specific
  API usage and helper boundaries.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-locale-less-date-format.md)
