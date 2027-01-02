# `no-fresh-idempotency-key-in-retry`

Reports fresh idempotency keys generated inside a configured retry callback, so
sequential retries after a lost response do not send distinct keys for the same
logical operation.

## Why and when

Enable this check in TypeScript or JavaScript code that retries write requests
using a retry helper. When a response is lost after the server commits the first
attempt:

1. Attempt 1 calls the retry callback, generates key `A`, and commits on the
   server.
2. The response is dropped, so the retry helper invokes the callback again.
3. Attempt 2 generates a fresh key `B` for the same logical operation.
4. Key-based deduplication treats `B` as a new request and creates a duplicate.

Whereas `react-no-shared-pending-id` addresses overlapping concurrent actions in
UI state, this check addresses sequential retries of one operation.

The rule resolves imports, barrel re-exports, local aliases, and helper calls
through semantic bindings and the shared import graph. It never bans UUID calls
globally and never guesses intent from a function or variable name.

## What it catches

Only explicitly configured retry helpers (`options.retries`), fresh-value
producers (`options.producers`), and key names (`options.keyFields` or
`options.keyHeaders`) participate.

A definite finding requires all of these resolved through bindings:

- A call to a configured retry helper whose callback is an inline function or
  arrow, a conditional choice of inline callbacks, or a locally resolved
  function (including via barrel re-exports and local `const` aliases).
- A call to a configured global producer (not shadowed, with optional
  `globalThis`/`window`/`self` prefix stripped) or module-export producer inside
  that retry callback or a resolved helper it calls.
- The fresh value flowing (directly, through immutable local aliases, template
  literals, string concatenation or supported string transforms, or helper returns) into a
  configured case-sensitive object field or case-insensitive HTTP header.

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

Header sinks cover `headers: { ... }` object literals, `new Headers(...)`
(object or tuple-array form), and `.set(...)` / `.append(...)` / `.setHeader(...)`.
Configured retry helpers may receive the callback positionally via
`callbackArgument` (default `0`) or on an options object via `callbackProperty`.

The check visits retry calls in class and object methods, JSX handlers and
wrapped expressions such as `void retry(...)`. A helper parameter with a
fresh default produces a new key when the argument is omitted or explicitly
`undefined`. A supplied stable string bypasses that default. When a spread
can move the argument or an opaque value can select the default, the check
reports uncertainty.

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

Passing a captured draft to a helper preserves its storage. Passing a new
empty object resets the storage on every attempt. When a destructured draft
comes from an unknown factory, the check cannot establish its lifetime.

Header methods require evidence about the receiver. The rule follows
`new Headers()`, global `Headers` annotations, `Request.headers`, and their
local aliases for `.set` and `.append`. It recognizes `.setHeader` on a
`ClientRequest` imported from `node:http` or `http`. Dynamic names on these
receivers, guarded header mutations, spread setter arguments and opaque
`Headers` initializers go
through `unanalyzable`. A `Map` or an unknown receiver stays quiet.

The following patterns stay quiet:

- Stable keys captured outside the retry callback.
- Draft objects whose key is initialized once outside the retry callback.
- Lazy initialization of captured storage (`key ??= ...`, `draft.idempotencyKey ??= ...`,
  `if (!key) key = ...`).
- Fresh values assigned to unconfigured fields such as `traceId` or `requestId`.
- Separate logical creates that each capture their own key outside their own
  retry call.
- Unconfigured retry helpers that happen to be named `retry`, or shadowed local
  bindings that hide a configured global.

Ambiguous or untraceable wiring — opaque callbacks, dynamic property/header
names receiving a fresh value, conditional/nullish fallbacks that mix a fresh
producer with an existing value, object spreads carrying a fresh value,
producer references passed without calling them, or helper nesting beyond the
depth limit — routes through `options.unanalyzable` (`advise` by default, or
`report` / `ignore`) rather than producing an ordinary finding.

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

## Limits

The rule traces bindings, local `const` aliases, destructured aliases, barrel
re-exports, namespace imports, immediate callbacks (IIFEs and `.then`/`.catch`/
`.finally`/`.map`/`.forEach`/`.flatMap`/`.reduce`), and resolved helper calls
up to depth 4. It does not execute arbitrary runtime dispatch or infer retry
semantics from unconfigured function names. Parse failures in selected files
report an incomplete check unless suppressed for the file. Other files still
contribute findings. A barrel can forward a configured external export with
`export *`. The rule follows circular star re-exports from either entry point.
Conflicting or unresolved star exports leave the identity uncertain.

Configuration, options, fix steps, suppression syntax, and effort behavior live
in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-fresh-idempotency-key-in-retry.md).
