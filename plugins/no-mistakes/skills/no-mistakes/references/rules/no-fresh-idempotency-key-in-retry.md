# `no-fresh-idempotency-key-in-retry`

Reports fresh idempotency keys generated inside a configured retry callback, so
sequential retries after a lost response do not send distinct keys for the same
logical operation.

```yaml
version: 2
rules:
  - rule: no-fresh-idempotency-key-in-retry
    scope: repository
    options:
      retries:
        - module: "@sample/retry"
          export: retry
          callbackArgument: 0
      producers:
        - global: crypto.randomUUID
        - module: node:crypto
          export: randomUUID
      keyFields:
        - idempotencyKey
      keyHeaders:
        - Idempotency-Key
      unanalyzable: advise
```

## Why and when

Enable this check in TypeScript or JavaScript code that retries write requests
using a retry helper. If attempt 1 commits and its response is lost, a retry
callback that calls a fresh-value producer sends a new idempotency key on
attempt 2, defeating server-side deduplication.

## What it catches

Only configured `options.retries`, `options.producers`, and `options.keyFields`
/ `options.keyHeaders` participate. Bindings, barrel re-exports, renamed
imports, namespace imports, local `const` aliases, and helper calls are resolved
through OXC semantic bindings and the shared import graph — never by identifier
spelling alone.

- Definite findings report the producer site, sink field or header (plus the
  enclosing call when known), retry call line, and a suggestion to retain one
  key per logical operation before the retry or initialize it once on the draft.
- Quiet patterns: keys captured outside retry, drafts initialized once outside
  retry, lazy initialization of captured storage, unconfigured tracing IDs,
  deliberate separate creates after success, unconfigured retry helpers, and
  shadowed globals.
- Ambiguous wiring (opaque callbacks, dynamic keys, conditional/nullish
  fallbacks mixing fresh and stable values, spreads carrying a fresh value,
  producer references passed uncalled, or call depth beyond 4) routes through
  `options.unanalyzable`.

An ordinary template produces a fresh key if any interpolation always
contributes a fresh value, even when another interpolation can reuse a
stored value. A tagged template whose tag is a configured producer or a
resolved helper returning a fresh key produces a fresh key; an unresolved tag
can discard its inputs, so a tagged template with a fresh substitution goes
through `unanalyzable`. Resolved helpers and template tags that read a `...rest`
parameter or `arguments` report a definite finding when the argument or
substitution reaching the key is statically indexed or destructured, and go
through `unanalyzable` when the rest array or `arguments` object is mutated,
aliased, spread, or iterated (such as `reduce` or `String.raw(parts, ...values)`).
Producer references passed uncalled in tag substitutions are recorded as
escapes through `unanalyzable`. Optional property reads such as `ids?.key` and
`ids?.key!` follow the same analysis as `ids.key`, while optional calls
(including `fn?.()!`) keep their unknown alternative. Reading a key
from an object rest binding also goes through `unanalyzable` when the
remaining properties may carry a fresh value.

A simple assignment yields its right-hand value and a comma expression yields its
last value. On a fresh receiver, `replace`, `replaceAll`, `slice`, `substring`
and `substr` can remove the fresh part. They produce an advisory by default
through `unanalyzable`, even for `crypto.randomUUID().replace(/-/g, "")`.
Callbacks returning a fresh value passed to `reduce`, `reduceRight`, `map`,
`flatMap`, `then`, or `catch` are reported through `unanalyzable` when the
call result flows into a configured key. `finally` discards its callback's
return value, so only side effects inside that callback are checked.

A field or header in a binding default counts only when the initializer runs.
An omitted or `undefined` input selects the default. An unknown input, a fresh
value behind an opaque object or array, or a candidate retry or producer
behind an unresolved import or re-export goes through `unanalyzable`.

A retry can call up to four resolved helpers, even when none of them
receives a key. If a helper returns a key, every return path must produce a
fresh value for a definite finding. A cached return, a possible fallthrough,
or a conditional assignment that may retain an existing key makes the result
uncertain. The same applies when analysis reaches a fifth helper or goes
beyond six nested expression steps.

A lazy guard must test the binding or property it assigns. For example,
`if (!key) key = crypto.randomUUID()` reuses a key declared outside the
callback. Moving `let key` inside the callback resets it on every attempt,
so the rule reports the write when the key reaches a configured field.
The same distinction applies to `??=` and `||=` on a new empty draft.
When a local key starts each attempt as `""`, `0` or `false`, both
`if (!key)` and `||=` select the replacement. These values bypass
`??=` and binding defaults.
A nested function can close over a new draft or scalar on each attempt.
An early return such as `if (draft.idempotencyKey) return` reuses a key
only when the draft survives the retry. Other guards that can skip a write,
including a conditional throw, make the result uncertain.

Defaults on nested object and array patterns apply when that part of the
input is missing. A computed property or unknown input that might select
a fresh default goes through `unanalyzable`. So do calls through opaque
producer factories and wrappers around a configured retry helper.

Header methods require evidence about the receiver. The rule follows
`new Headers()`, global `Headers` annotations, `Request.headers`, and their
local aliases for `.set` and `.append`. It recognizes `.setHeader` on a
`ClientRequest` imported from `node:http` or `http`. Dynamic names on these
receivers, guarded writes and spread setter arguments go through
`unanalyzable`. A `Map` or an unknown receiver stays quiet.

## Options and defaults

This rule is off by default. Unknown options fail config load with exit status
`2`.

- `retries` (required, non-empty): configured retry helpers.
  - `module`: non-empty import specifier or repository module path.
  - `export`: non-empty exported symbol or dotted static member path.
  - `callbackArgument`: optional zero-based argument index (default `0`, must be
    `< 32`).
  - `callbackProperty`: optional non-empty property name when the callback lives
    inside an options object at `callbackArgument`. Omit unused options. Explicit
    null values are invalid.
- `producers` (required, non-empty): each entry sets **either** `global`
  (unshadowed dotted call path such as `crypto.randomUUID`) **or** both
  `module` and `export` (such as `{ module: node:crypto, export: randomUUID }`).
- Use dot-separated identifiers for exports and globals. Use `default.retry`
  for a method on a default export and `retry` for a named export. A leading
  `globalThis.`, `window.`, or `self.` on a global is optional. Duplicate
  targets after normalization are invalid.
- `keyFields`: case-sensitive object property names carrying an idempotency key.
- `keyHeaders`: case-insensitive HTTP header names carrying an idempotency key.
- At least one entry must be present in `keyFields` or `keyHeaders`.
- `unanalyzable`: `advise` (default, inherits top-level `unanalyzable`),
  `report`, or `ignore`.

Standard filters (`projects`, `scope`, `include`, `exclude`, `message`) also
apply. Both CLI `check` and async Node `check()` / `analyzeProject()` share the
same prepared fact pass and report.

## Valid example

```ts
import { retry } from "@sample/retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function submit(draft: Record<string, unknown>) {
  const idempotencyKey = crypto.randomUUID();
  await retry(() => createItem({ ...draft, idempotencyKey }));
}
```

## Counterexample

```ts
import { retry } from "@sample/retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function submit(draft: Record<string, unknown>) {
  await retry(() => createItem({ ...draft, idempotencyKey: crypto.randomUUID() }));
}
```

## Fix

Generate and retain the idempotency key once for the logical operation before
calling the retry helper, initialize it once on the draft object outside the
retry callback, or use `??=` on storage that survives all attempts.

## Suppression

Use `no-mistakes-disable-next-line`, `no-mistakes-disable-line`, or
`no-mistakes-disable-file` with `no-fresh-idempotency-key-in-retry`:

```ts
// no-mistakes-disable-next-line no-fresh-idempotency-key-in-retry -- backend deduplicates by payload hash
await retry(() => createItem({ ...draft, idempotencyKey: crypto.randomUUID() }));
```

## Limits

Follows bindings, immutable local aliases, barrel re-exports, immediate
callbacks (IIFEs and `.then`/`.catch`/`.finally`/`.map`/`.forEach`/`.flatMap`/
`.reduce`), and resolved helper calls up to depth 4. Does not guess retry
intent from function names or ban UUID producers outside configured retry
helpers and key sinks.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted and emits an analysis
warning stating the effective effort is `max`.
