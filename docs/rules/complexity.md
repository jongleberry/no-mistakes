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

Because the shared AST parser accepts CommonJS wrapper syntax (top-level
`return` and `new.target`) in `.js` files governed by explicit or implicit
CommonJS package mode even when `test-no-duplicate-bodies` is off, existing
`complexity` configurations now score functions in those files instead of
skipping them as parse errors.

The rule is **opt-in** (disabled by default).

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
that cannot be read. An import that provably names a function, type or module
of the same file is not a macro and shadows nothing. A
block handler may end in `.call()` or `?`, and a misplaced `else` is
unanalyzable. A same-name macro from anywhere
else, or a body that does not parse, stays opaque.
Opaque macro arguments follow the rule's unanalyzable policy at their source
location. Other functions in the file still receive scores. Macro expansions
are outside the analysis.

Legacy functions can keep a higher ceiling in `baselineFile`. An entry for a
deleted file is reported, because it would apply again to a new file at that path.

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/complexity.md).

## File totals

A file can accumulate many branches while every function stays small.
With `max: 4` and `fileMax: 3`, these functions score 2 and 1 and pass at 3.

```ts
export const magnitude = (x: number) => x < 0 ? -x : x;
export const identity = (x: number) => x;
```

As a counterexample, replacing the second function with
`const clamp = (x: number) => x < 0 ? 0 : x` raises the total to 4. Each
function still passes. The file finding names the three largest contributors
or all of them if fewer. Extracting a helper in the same file adds a base point.

The optional total sums existing McCabe scores, including the starting point
for each nested callable. Only fully analyzed files get totals. A baseline
can grandfather a higher file score independently of function ceilings.
A recorded score of 50 allows 50 and rejects 51 even if every function still
passes. Once the file meets its configured limit, the baseline entry becomes
stale. SCC counts tokens, so its totals can differ from McCabe scores.
An explicit null limit is an error because silently dropping the cap would
let a file grow unchecked.
