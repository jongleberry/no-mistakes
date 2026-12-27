# `complexity`

## Why and when

Functions with high McCabe cyclomatic complexity hide control-flow branches, make
unit testing expensive, and increase agent edit mistakes. Enable `complexity`
when you want deterministic, AST-based per-function complexity limits across
TypeScript/JavaScript, Rust, C#, Swift, PHP, Ruby, Java, Kotlin, Go and Python with folder-level caps and a committed baseline
ratchet for legacy hotspots.

TS/JS files are walked from the shared `oxc` AST already parsed during the
request's `CheckFactMap` pass (no second parse). Rust files are parsed with
`syn` through the request's `SourceStore`.
C# and Swift use tree-sitter. Each method, constructor, function and closure owns its branches. A switch adds one decision per non-default case or non-discard arm. A Swift guard and a null-coalescing expression each add one.

The rule is **opt-in** (disabled by default).

```yaml
version: 2
rules:
  - rule: complexity
    scope: repository
    include:
      - src/**/*.{ts,tsx,js,jsx,rs}
    options:
      max: 4
      fileMax: 50
      thresholds:
        - paths: ["src/parsers/**"]
          max: 8
          fileMax: 75
```

Go counts one per `if`, `for`, non-default switch or select case, `&&` and
`||`. Methods include the receiver type in their names. Python counts
`if` and `elif`, loops, conditional expressions, each `and` and `or`, each
comprehension generator and filter, each `except`, each refutable
`match` case and each guard. A capture or wildcard fallback adds no branch.
Python counts eager signature and class annotations, excluding local variable
annotations and annotations postponed by `from __future__ import annotations`.
Both start at one and score nested functions
separately. A leading line comment at column one excludes a generated file.
Go and PHP accept `// Code generated … DO NOT EDIT.`. Python, Ruby and PHP
accept `# Code generated … DO NOT EDIT.`. In PHP the comment can follow
the opening `<?php` tag.

## What it catches

Each function, method, arrow function, closure, or default trait method starts
at complexity `1` and adds `1` for every decision point inside its body (nested
functions, callbacks, and closures are counted separately so inner helpers do
not inflate the outer function):

- **TypeScript / JavaScript (`oxc`)**:
  - `if` / `else if` (plain `else` adds `0`)
  - conditional ternary (`? :`)
  - logical short-circuit operators (`&&`, `||`, `??`)
  - logical assignment operators (`&&=`, `||=`, `??=`)
  - `switch` `case` clauses (`default` adds `0`)
  - loops (`for`, `for..in`, `for..of`, `while`, `do..while`)
  - `try` / `catch` clauses (Promise `.catch()` method calls add `0`)
  - optional chaining (`?.`, `?.[ ]`, `?.( )`) when `options.countOptionalChaining: true` (default `false`)
  - TypeScript type annotations, conditional types, and overload signatures without bodies add `0`
- **PHP (tree-sitter)**: Functions, concrete methods, anonymous functions and
  arrow functions start separate counts. Each PHP 8.4 property hook with a
  block or arrow body also starts its own count, including on promoted
  properties. A closure inside a hook counts separately. Property defaults
  and hooks without bodies add nothing. Each `if`, `elseif`, loop, ternary,
  `catch`, non-default `switch` case or non-default `match` arm adds one.
  `&&`, `||`, `and`, `or`, `??` and `??=` each add one. Grouped values in a
  single `match` arm count once. Abstract methods have no body to score.
  Callable names include the enclosing namespace, for example `Billing::Service::route`.
- **Ruby (tree-sitter)**: Methods, singleton methods, lambdas and blocks own
  separate counts. Each `if`, `elsif`, `unless`, ternary, loop, `rescue`, `when`
  or pattern-matching `in` clause adds one, including modifier forms. Pattern
  guards add one more. The short-circuit operators `and`, `or`, `&&`, `||`,
  `&&=` and `||=` each add one. An unconditional `else` adds zero.
- **Rust (`syn`)**:
  - `if` / `else if` (including `if let`) and `let ... else` diverging branches
  - `while` (including `while let`), `for`, and `loop`
  - non-wildcard `match` arms (`_` adds `0`) plus `match` arm guards (`if cond`)
  - try operator (`?`)
  - logical short-circuit operators (`&&`, `||`)
  - free `fn`, `impl` methods, trait default methods, nested `fn`, and closures (each counted separately; nested symbols are qualified with `::` by enclosing scope in both TS/JS and Rust)

Java counts methods and constructors that have bodies, including compact record
constructors. Lambdas have separate scores. Each `if`, ternary expression, loop,
`catch`, `&&`, `||`, switch guard and non-default `case` label adds one. A label
listing several constants counts once. Abstract signatures add no score.

Kotlin counts functions with block or expression bodies, lambdas, anonymous
functions, initializer blocks, secondary constructors and implemented accessors
separately. Each `if`, loop, `catch`, `&&`, `||`, Elvis operator (`?:`) and
non-`else` entry in a `when` adds one. Several conditions sharing an entry count
once. Declaration-only signatures add no score.

Files that fail to read or parse emit an `unanalyzable` diagnostic routed
through `options.unanalyzable` (`report`, `advise`, or `ignore`) without
aborting analysis of valid files.

Rust macro arguments that parse as comma-separated expressions contribute
their decision points, as do the value and count in a `vec!` repetition.
`serde_json::json!` objects (keys and values) and arrays count their nested
decisions once, and each `tokio::select!` branch adds one decision, a `, if`
precondition another, and `else` none; futures, preconditions and handlers are
scored as ordinary code. Both macros are recognized by their qualified path or
an explicit `use` in the same module or block (including `as` renames); a
name shadowed by a `macro_rules!` declared before the call (including one a
`#[macro_use]` module leaks, read from its file when it is `mod name;`) or
imported two ways is unanalyzable, as is any name after a `#[macro_use]` module
that cannot be read (missing, ambiguous between `name.rs` and `name/mod.rs`,
`#[path]` or a `cfg_attr` that may set one, or a parse error), and so is any
name after a `#[cfg_attr(..., macro_use)]` module; a macro call in
a `#[macro_use]` module is treated the same, since it may expand to a
`macro_rules!`. Module files are read through the request's source store. An import that provably names a function, type or
module of the same file is not a macro and shadows nothing (a private `use` of
the same name in the target module is invisible to importers outside it and its
descendants; `pub`/`pub(...)` and glob re-exports stay ambiguous); an import whose
target is not in the file stays ambiguous. To fix an unanalyzable call, qualify
it (`serde_json::json!`) or move the shadowing `macro_rules!` after it. A
block handler may end in `.call()` or `?`, and a misplaced `else` is
unanalyzable. A same-name macro from anywhere
else, or a body that does not parse, stays opaque.
Opaque macro arguments follow the rule's unanalyzable policy at their source
location. Other functions in the file still receive scores. Macro expansions
are outside the analysis.

## Options and defaults

The configuration loader rejects unknown option names before scanning any files.

- `max` (`number`, optional, default: `15`): Default maximum cyclomatic
  complexity allowed per function. Must be a positive integer (`>= 1`).
- `fileMax` is a positive integer, off by default. It caps the sum of all
  function scores in a fully analyzed file. SCC counts tokens, so recalculate
  limits from McCabe scores before migrating. Omit `fileMax` to leave it
  unset. Explicit `null` fails configuration validation at both the rule and
  folder levels.
- `thresholds` accepts ordered entries with `paths` and at least one of
  `max` or `fileMax`. Each limit uses the first matching entry that supplies
  it, then its global setting. A folder can enable file totals on its own.
- To grandfather a file, use the optional `fileTotals` array in the version 1
  baseline. For example, `{"version":1,"entries":[],"fileTotals":[{"file":"src/legacy.ts","max":55}]}`
  raises only the file ceiling. Function entries and inline exceptions remain
  separate. With `fileMax: 50`, totals 51–55 pass, 56 fails, and reaching 50
  flags the entry for removal. File totals apply only where a file limit is
  active. Record each path once. When a score improves, lower its recorded
  maximum in the same change. Never raise it to accommodate new branches.
  Start with the three largest contributors. Simplify branching or move a cohesive responsibility
  into another module. Only `no-mistakes-disable-file complexity` suppresses
  a file total. Line directives affect individual functions.
- `baselineFile` (`string`, optional): Repository-relative path to a committed
  JSON baseline file (`version: 1`). Each entry `{ file, symbol, max, reason? }`
  sets a ratchet ceiling for an existing complex function (using `::`-qualified
  names for nested or member symbols, and line-independent scope-local ordinals
  such as `arrow#1`, `anon#1`, `class#1`, or `closure#1` for anonymous
  callables). Same-named callables use a fingerprint of their source text
  after the qualified name, so inserting another same-named callable preserves
  existing keys. Byte-identical callables with the same qualified name share
  a baseline key. Rust trait implementations include the trait in the
  qualified name, such as `<Value as Display>::fmt`. Editing a fingerprinted
  callable can change its key. Use the
  reported symbol when updating older ordinal entries. Exceeding `max` fails. For files analyzed
  in the current run, once a recorded function drops to or below its folder
  threshold or is removed from that file, the rule flags the stale baseline entry
  so the ratchet tightens. A stale `exceptions` entry is reported at its line in the config file,
  and a stale `baselineFile` row, including a `fileTotals` row, at its line in that file.
  `no-mistakes-disable-file complexity` in the named file also hides its stale
  entries, in the config and in the baseline. Files omitted from a partial run (or unanalyzable files)
  are skipped for stale-entry checks so partial runs never report false positives.
  A run over the whole repository also reports an entry whose file was deleted, on
  that entry's line in the baseline file. Entries outside the rule's scope are left alone,
  and a file that Git still tracks, for example in a sparse checkout, is not deleted.
  `file` is a path and never a glob: `app/users/[id]/page.tsx` names one file.
- `exceptions` (`Array<{ file: string, symbol: string, max: number, reason?: string }>`,
  optional, default: `[]`): Inline per-function baseline ceilings using the same
  schema and stale-entry ratchet as `baselineFile`. Duplicate `(file, symbol)`
  entries across `baselineFile` and `exceptions` are rejected.
- `countOptionalChaining` (`boolean`, optional, default: `false`): When `true`,
  each C#, Swift or TS/JS optional-chaining step (`?.`, `?.[ ]`, `?.( )`) counts as `+1`.
- `unanalyzable` (`"report" | "advise" | "ignore"`, optional, default: `"report"`):
  Controls how files that fail to read or parse are handled (`report` fails the
  check, `advise` emits a non-failing advisory, `ignore` omits the diagnostic).

### Baseline and exceptions

Commit a baseline JSON file to ratchet legacy hotspots without loosening the
repository threshold for new code:

```json
{
  "version": 1,
  "entries": [
    {
      "file": "src/legacy.ts",
      "symbol": "legacyDispatch",
      "max": 22,
      "reason": "Tracked refactor"
    }
  ]
}
```

```yaml
version: 2
rules:
  - rule: complexity
    scope: repository
    options:
      max: 15
      baselineFile: .complexity-baseline.json
```

Keep the baseline outside `.no-mistakes/`: that folder holds only
configuration, and an unknown file in it stops every command.

## Valid example

```ts
// src/clean.ts
export function classify(score: number): string {
  if (score >= 90) {
    return "high";
  }
  if (score >= 60) {
    return "medium";
  }
  return "low";
}
```

## Counterexample

```ts
// src/branchy.ts
export function routeRequest(
  method: string,
  auth: boolean,
  admin: boolean,
  retry: boolean,
  cached: boolean,
): string {
  // Reported: complexity 6 exceeds threshold 4
  if (method === "POST" && auth) {
    return admin ? "admin-write" : "user-write";
  }
  if (retry || cached) {
    return "fallback";
  }
  return "read";
}
```

## Fix

Extract cohesive branches into focused helper functions (each helper has its own
complexity budget) or simplify redundant conditionals:

```ts
// src/branchy.ts
function handleWrite(admin: boolean): string {
  return admin ? "admin-write" : "user-write";
}

function handleRead(retry: boolean, cached: boolean): string {
  return retry || cached ? "fallback" : "read";
}

export function routeRequest(
  method: string,
  auth: boolean,
  admin: boolean,
  retry: boolean,
  cached: boolean,
): string {
  if (method === "POST" && auth) {
    return handleWrite(admin);
  }
  return handleRead(retry, cached);
}
```

## Suppression

Use `// no-mistakes-disable-file complexity` at the top of a TS/JS or Rust file,
`// no-mistakes-disable-line complexity` on the function declaration line, or
`// no-mistakes-disable-next-line complexity` directly above it:

```ts
// no-mistakes-disable-next-line complexity
export function legacyDispatch(a: boolean, b: boolean, c: boolean, d: boolean) {
  return a && b && c && d;
}
```

## Node API

The configured `complexity` rule runs through asynchronous `check()` and
`analyzeProject()` check reports. For direct per-function complexity metrics
without configuring a rule, call asynchronous `complexity(options)` (`complexityJson`),
which returns a `ComplexityReport` containing `filesAnalyzed`, `functions`
(`FunctionComplexity[]`), and `unanalyzable` (`ComplexityUnanalyzableFile[]`).
`filesAnalyzed` counts fully analyzed files. A partially analyzed Rust file can
contribute completed function scores and one unanalyzable entry per opaque macro.
Rule configuration types `ComplexityRuleOptions`, `ComplexityThreshold`,
`ComplexityFolderThreshold`, `ComplexityCombinedThreshold`, `ComplexityFileOnlyThreshold`,
`ComplexityBaselineEntry`, `ComplexityFileTotal`, `ComplexityBaseline`, `ComplexityOptions`,
`ComplexityReport`, `FunctionComplexity`, and `ComplexityUnanalyzableFile` are
exported from `no-mistakes`.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

- `rust-max-lines-per-file` — cap physical line counts of Rust source and test files.
- [`csharp-max-lines-per-file`](csharp-max-lines-per-file.md) — cap physical line counts of C# source and test files.
