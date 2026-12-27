# `no-mistakes/require-options-on-imported-call`

## Why

Some imported APIs are only safe when a caller passes a statically visible
options object with required keys, such as a DNS timeout or abort signal, or
avoids conflicting sibling options in the same object literal.
The same check can target a global with no local binding, a local parameter
helper (`localNamePatterns`), or a terminal method whose receiver matches a
configured static shape or `**` named suffix, such as `client.responses.create`
or `getClient().responses.create`. A known suffix also identifies calls like
`stores[i].items.add({})` and `(primary || backup).items.add({})`.

Options are often assembled before a call. A file-scoped sibling check can
catch `{ mode: "quiet", delay: 2 }` even when the consumer is unknown.
It also catches `{ mode: flag ? "quiet" : "normal", ...(flag ? { delay } : {}) }`.
An enclosing delay in `{ delay, settings: { mode: "quiet" } }` is independent
of the nested mode and passes.

An opt-in spelling selector (`identifierNamePatterns`) instead covers every
direct call of a name, whatever it is bound to, for projects where the name
itself is the contract.
Spelling-based matchers miss renamed imports, namespace members, and CommonJS
bindings, and they can flag a shadowed local with the same name.

## Disallowed

```ts
import { validateUrl as checkUrl } from "ssrf-guard/node";
import * as ssrf from "ssrf-guard/node";

const { validateUrl: fromNs } = ssrf;

await checkUrl(url);
await checkUrl?.(url);
await checkUrl(url, {});
await checkUrl(url, { ...opts });
await fromNs(url);
await checkUrl(url, { timeoutMs: undefined });
await checkUrl(url, { signal: void 0 });
await checkUrl(url, { ["timeoutMs"]: undefined as number | undefined });

createResponse();
createResponse({ ...opts });
globalThis.createResponse(input);
client.responses.create(input);
client?.responses?.create();
```

```ts
getClient().responses.create({ model });
getClient().beta.responses.create({ model });
(await getAsyncClient()).responses.create({ model });
this.client.responses.create({ model });

function run(createHelper) {
  return createHelper({ model });
}

function runWithDeps(deps) {
  const { createHelper } = deps;
  return createHelper({ model });
}
```

```ts
import { enqueue } from "@example/jobs";

enqueue({ deduplication: { mode: "debounce", ttl: 1 } });
```

## Allowed

```ts
import { validateUrl as checkUrl } from "ssrf-guard/node";
import * as ssrf from "ssrf-guard/node";

const { validateUrl: fromNs } = ssrf;

await checkUrl(url, { timeoutMs });
await checkUrl?.(url, { timeoutMs });
await ssrf.validateUrl(url, { signal });
await ssrf?.validateUrl(url, { signal });
await fromNs(url, { timeoutMs });
await checkUrl(url, { timeoutMs: DNS_TIMEOUT_MS, ...rest });
await checkUrl(url, { timeoutMs: undefined, signal });
await checkUrl(url, { timeoutMs: maybeTimeoutMs });

createResponse({ signal });
createResponse?.({ signal });
globalThis.createResponse({ signal });
client.responses.create({ signal });
client.chat.responses.create({ signal });
```

```ts
getClient().responses.create({ model, signal });
getClient().beta.responses.create({ model, signal });
(await getAsyncClient()).responses.create({ model, signal });
this.client.responses.create({ model, signal });
getClient().create({ model });

function run(createHelper) {
  return createHelper({ model, signal });
}

function runWithDeps(deps) {
  const { createHelper } = deps;
  return createHelper({ model, signal });
}
```

```ts
import { enqueue } from "@example/jobs";

enqueue({ deduplication: { mode: "debounce" } });
enqueue({ deduplication: { mode: "throttle", ttl: 1 } });
```

## Limits

A receiver method named `call` or `apply`, such as `client.apply(input)`, is that method. Forwarding stops at the first configured target, including a method named `call`
or `apply` reached after another forwarding step. Unmatched nested intrinsic
forwarding uses its explicit receiver, so `createResponse.call.call(other, null, input)`
uses `other` as its target.

An opaque `.apply` list or an argument spread at or before the configured position produces the missing-options finding on a recognized target. This also
applies to a spread in the literal array passed to `.apply`. A spread after the
options position leaves that position known.

Another file's re-export is not visible here. `import { check } from "./barrel.mjs"; check(url)` stays unreported when `barrel.mjs` is `export { validateUrl as check } from "ssrf-guard/node"` or `export * from "ssrf-guard/node"`. A parameter default such as `function run({ validateUrl } = guard)` is not judged, because the caller can pass a different object. `const check = (0, validateUrl)` is still `validateUrl`. `const check = validateUrl<string>` is still `validateUrl`. `import * as guard from "ssrf-guard/node"; const api = guard; api.validateUrl(url)` is still `validateUrl`.

## Related rules

- [`async-call-disposition`](async-call-disposition.md) uses the same import
  provenance matcher for explicit promise handling.
- [`ts-no-const-aliases`](ts-no-const-aliases.md) bans `const` aliases that
  would otherwise hide the imported binding.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/require-options-on-imported-call.md)
