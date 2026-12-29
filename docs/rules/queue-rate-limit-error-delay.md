# `queue-rate-limit-error-delay`

Requires a positive delay duration when constructing or calling a configured
rate-limit error, so worker processors do not drop an upstream provider's
`Retry-After` cooldown.

## Why and when

When an upstream API responds with `429 Too Many Requests` and a `Retry-After`
header, throwing a queue rate-limit error without supplying that delay drops the
provider's cooldown and falls back to the worker's default limiter window or
immediate retries. This rule is opt-in and disabled by default: configure
`options.targets` for the queue package or internal error module your workers
throw. (For per-process `worker.rateLimit(ms)` calls and multi-job shared queue
rate limits, see [`queues check`](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md#per-process-worker-rate-limit).)

## What it catches

A relative target can identify a module from the repository root even when
all source files live in subdirectories.

Using the prepared canonical call graph, the rule checks every `new`
construction and direct call that resolves to a configured `(module, export)`
target, including renamed imports, namespace imports (`mq.Worker.RateLimitError`,
`mq.GroupRateLimitError`), static members (`Worker.RateLimitError`), barrel
re-exports (`export { ... } from` and `export * from`), workspace packages,
tsconfig path aliases, and immutable local `const` aliases.

A call is a definite finding when:

- **Instance-property targets (`instanceDelayProperty` set):** the constructed
  instance is thrown (or discarded) without attaching `instanceDelayProperty`
  via `Object.assign(new Target(), { delayMs })` or an unconditional same-block
  assignment (`err.delayMs = ...` / `Object.assign(err, { delayMs })`), or sets
  `instanceDelayProperty` to `undefined`, `void <expr>`, `null`, `NaN`,
  `±Infinity`, a boolean, a string, an array, an object, or a number `<= 0`.
- **Positional argument targets (`instanceDelayProperty` and `delayProperty`
  omitted):** the argument at `delayArgument` (default `0`) is omitted or proven
  to be `undefined`, `void <expr>`, `null`, `NaN`, `±Infinity`, a boolean, a
  string, an array, an object, or a number `<= 0` (including through immutable
  same-file `const` aliases).
- **Options-object targets (`delayProperty` set):** the argument at
  `delayArgument` is omitted, is not an object (for example `undefined`, `null`,
  a string, a number, or an array), or is a closed object literal / immutable
  `const` object that omits `delayProperty` or sets it to `undefined`,
  `void <expr>`, `null`, `NaN`, `±Infinity`, a non-number, or a number `<= 0`.

A positive finite numeric literal (such as `5000`) or a dynamic delay
expression (such as `retryAfterMs` or `parseRetryAfter(headers)`) satisfies the
delay check. Unrelated local error classes and imports from non-configured
modules are ignored.

A long chain of constants or a large earlier argument can exhaust the analysis
budget before the rule reaches the delay. The rule reports that it could not
verify the delay because the skipped expression could still be an invalid literal.

## Valid example

```ts
import { GroupRateLimitError, Worker } from "glide-mq";

export async function fetchProvider(retryAfterMs: number): Promise<never> {
  throw Object.assign(new Worker.RateLimitError(), { delayMs: retryAfterMs });
}

export async function fetchGroup(retryAfterMs: number): Promise<never> {
  throw new GroupRateLimitError(retryAfterMs);
}
```

## Counterexample

```ts
import { Worker } from "glide-mq";

export async function fetchProvider(): Promise<never> {
  throw new Worker.RateLimitError();
}
```

## Related rules

- [`queues check`](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md#per-process-worker-rate-limit)
  reports `worker-rate-limit-per-process` for `worker.rateLimit(ms)` calls,
  `shared-queue-rate-limit` for rate limits on multi-job queues, and
  `debounce-ttl` for dead `ttl` values in debounce-mode `deduplication`.
- [`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) reports single
  enqueues inside open loops.
- [Unbounded job retention](unbounded-job-retention.md) enforces bounded job
  retention.

CLI: `no-mistakes check --root . --format json`. Node API: `check()` and
`analyzeProject()`.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/queue-rate-limit-error-delay.md).
