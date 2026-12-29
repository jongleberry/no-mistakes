# `no-mistakes/require-options-on-imported-call`

## Why

Some imported APIs are only safe when a caller passes a statically visible
options object with required keys, such as a DNS timeout or abort signal.
The same check can target a global with no local binding, a local parameter
helper (`localNamePatterns`), or a terminal method whose receiver matches a
configured static shape or `**` named suffix, such as `client.responses.create`
or `getClient().responses.create`.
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

## Options

```js
{
  rules: {
    "no-mistakes/require-options-on-imported-call": [
      "error",
      {
        targets: [
          {
            sourceSpecifierPatterns: ["ssrf-guard/node"],
            calleeNamePatterns: ["validateUrl"],
            optionsPosition: 2,
            requiredProperties: ["timeoutMs", "signal"],
          },
          {
            globalNamePatterns: ["createResponse"],
            optionsPosition: 1,
            requiredProperties: ["signal"],
          },
          {
            localNamePatterns: ["createHelper"],
            optionsPosition: 1,
            requiredProperties: ["signal"],
          },
          {
            receiverPatterns: ["**.responses"],
            calleeNamePatterns: ["create"],
            optionsPosition: 1,
            requiredProperties: ["signal"],
          },
          {
            sourceSpecifierPatterns: ["@example/jobs"],
            calleeNamePatterns: ["enqueue"],
            optionsPosition: 1,
            forbiddenSiblingOptions: [
              {
                objectPath: "deduplication",
                whenProperty: "mode",
                whenValue: "debounce",
                forbidProperty: "ttl",
              },
            ],
          },
        ],
      },
    ],
  },
}
```

- `targets` is an array of target groups. Empty `targets` disables call checks.
  A target uses one selector kind:
  - Imported: `sourceSpecifierPatterns` and `calleeNamePatterns`. Glob or
    `/regex/` strings select the import specifier and exported callee name.
    A target is exactly one kind. Adding `globalNamePatterns` to an imported
    target fails at config load.
  - Global: `globalNamePatterns` matches the callee name. Bare calls use
    source text `global`. `globalThis.name`, `window.name`, `self.name`, and
    `global.name` match the same names when that root is not a local binding.
  - Local: `localNamePatterns` is an opt-in selector for an injected helper
    callee name. It matches a direct parameter binding (including defaulted,
    destructured, and renamed parameter bindings) and a name destructured from a
    parameter (object or array destructure, including nested, chained, or
    static-property chains from a parameter). Local targets report source text
    `local`. They never match imported bindings (ESM or `require()`), globals,
    ambient declarations, `catch` bindings, local function declarations, or
    variables initialized from non-parameter expressions. Reassigned parameters
    and reassigned destructured bindings are excluded. A defaulted renamed
    destructure (`const { createHelper: invoke = fallback } = deps`) does not
    match the original property name.
  - Spelling: `identifierNamePatterns` (glob or `/regex/` strings) matches a
    direct identifier call by the name as written, whatever it is bound to: a
    local `const`, a renamed import, a parameter, a local function or a global.
    Report source text is `identifier`. It does not match a member call
    (`obj.submit()`, `submit.call()`, `submit.apply()`), `new submit()`, a tagged
    template, or a call through another name (`const send = submit; send()`).
    A call another selector already reported is not reported again.
  - Receiver shape: `receiverPatterns` plus `calleeNamePatterns`. The terminal
    method name must match, and the static dotted receiver must match a
    pattern. `*` is one segment, `**` is any prefix (`**.responses` also
    matches `responses`), and `/regex/` is tested against the dotted path
    without added anchors. A `**` glob with an exact named suffix (such as
    `**.responses` or `**.beta.responses`, with no wildcards or empty segments
    in the suffix) also matches when the receiver is rooted at a call result
    (`getClient().responses.create`), an awaited call result
    (`(await getClient()).responses.create`), `this`
    (`this.client.responses.create`), a computed lookup (`clients[i].responses.create`),
    a logical or conditional expression (`(primary || backup).responses.create`
    or `(flag ? a : b).responses.create`), or a static property chain off one of
    them (`getClient().beta.responses.create`). The named suffix must match
    the trailing segments exactly, so unrelated calls like `getClient().create()`
    never match. Patterns without a leading `**` and named suffix (including
    `*.responses`, bare `**`, `**.*`, `**.res*`, `client.**.responses`, and
    `/regex/`) keep their static identifier-rooted meaning. `client.responses.create`
    matches `*.responses`; `client.chat.responses.create` does not. Glob matching preserves property
    boundaries: `client["foo.responses"]` and `client["foo/responses"]` do not
    match `client.foo.responses`. Literal slash and percent bytes in a pattern
    remain literal, so `client.foo/responses` matches the single slash-containing
    property. Percent-encoded-looking keys keep their literal text.
    Regex selectors retain joined dotted text: a literal dotted key can have
    the same regex input as nested properties. Use a glob when those boundaries
    must remain distinct.
    A target that sets more than one selector kind (`sourceSpecifierPatterns`,
    `globalNamePatterns`, `localNamePatterns`, `identifierNamePatterns`,
    `receiverPatterns`), omits
    its kind, or uses a slash-wrapped pattern that does not compile (`/[/`,
    `/(/`, `/*/`) fails at config load in ESLint and Oxlint. It does not load
    and then match nothing.
    A value that starts with `/` is a wrapped regex, not a glob, for imported
    targets as well as global and receiver targets. The body cannot contain an
    unescaped `/`. `/^@acme/http$/` and `/abs/**` fail at config load. Write a
    package path as a glob that does not start with `/` (`@acme/http` or
    `@acme/**`), or escape the slash (`/^@acme\/http$/`).
    Each group also sets:
  - `optionsPosition`: one-based argument index of the options object.
  - `requiredProperties`: property names that must be statically present with a
    value that is not definitely `undefined`. Required unless
    `forbiddenSiblingOptions` is configured.
  - `forbiddenSiblingOptions`: opt-in list of mutually incompatible sibling
    options in the same object literal (either at the root of the options object
    or under a nested static `objectPath`). Each entry has:
    - optional `objectPath`: dotted string or array of up to 16 property names
      selecting a nested object literal (e.g. `"deduplication"` or
      `["job", "deduplication"]`). Empty segments and paths longer than 16
      segments fail at config load.
    - `whenProperty`: sibling property name whose value triggers the conflict.
    - `whenValue`: exact `string | number | boolean | null` value compared
      strictly (`===`, no coercion). Resolved from literals, expression-free
      templates, unary `+`/`-` numeric literals, transparent TypeScript
      wrappers, and immutable single-definition `const` bindings.
    - `forbidProperty`: distinct sibling property name that must not be
      statically present with a non-definitely-`undefined` value (accessors and
      methods count as present). Setting `whenProperty === forbidProperty` fails
      at config load.
    - optional `message`: custom report text for this conflict. When omitted, a
      target or top-level `message` is used only if `requiredProperties` is not
      set on the target; otherwise the default `forbiddenSiblingOption` message
      is reported.
    Keys are read left to right; a spread or dynamic computed key clears
    earlier properties (so keys written *after* it remain checked, while keys
    written *before* it stay unproven). A target must specify at least one of
    `requiredProperties` or `forbiddenSiblingOptions`.
  - optional `propertyMatch`: `"any"` (default) or `"all"`.
  - optional `message`: replaces the report text for that target.
  - optional `allowedValueCallees`: opt-in value validation. Maps a property
    name to the imported factory names allowed as its value. When the property
    is present and its value is a call or `new` of anything else, the call is
    reported as `invalidOptionValue`. A factory resolves through named,
    renamed (`import { approvedAgent as make }`), default
    (`import fetchItem from "pkg"` and `import { default as fetchItem }`, matching
    callee name `default` or the local binding), namespace, `import agents = require("pkg")`, and
    `require()` bindings (`agents.approvedAgent()`, `const { otherAgent } = require("pkg")`).
    A static member of those modules is that exported name. Only a call or `new`
    whose callee resolves to an imported binding outside the list is reported. A callee
    that is not an import (`this.make()`, a local function) or is shadowed is not judged,
    and neither are dynamic members, conditionals, spreads and other non-call values. A plain
    identifier value, whether shorthand (`{ agent }`) or `{ agent: agent }`,
    is rejected unless `allowShorthand` is `true`. Applies to imported, global
    and receiver targets.
  - optional `allowShorthand`: boolean, default `false`. Accepts a plain identifier
    value (`{ agent }` or `{ agent: agent }`) for properties validated by `allowedValueCallees`.
  - optional `maxArguments`: opt-in maximum argument count (integer, at least
    0). A call with more arguments is reported as `tooManyArguments`. For
    `.call` and `.apply` the count excludes the receiver. A call with any spread argument skips this
    check.

  Without these options only presence is checked, as before.

```ts
// { optionsPosition: 2, requiredProperties: ["agent"],
//   allowedValueCallees: { agent: ["approvedAgent"] }, maxArguments: 2 }
import { send } from "@example/transport";
import { approvedAgent, otherAgent } from "@example/agents";
await send(request, { agent: otherAgent() }); // invalidOptionValue
await send(request, { agent: approvedAgent() }); // ok
await send(request, { agent }, extra); // tooManyArguments
// fix: await send(request, { agent: approvedAgent() });
```

- Top-level `forbiddenSiblingOptions` uses the same entry fields as a call
  target. It checks every object literal in the selected files, even without
  `targets`. Each `objectPath` starts at the literal being checked. For example,
  use `[{ whenProperty: "mode", whenValue: "quiet", forbidProperty: "delay" }]`
  to flag `{ mode: "quiet", delay: 2 }`. Remove `delay` for quiet mode.
  A ternary value can trigger the check in either arm. Inline object spreads,
  including ternaries and `flag && { delay }`, contribute possible siblings.
  The check tries up to 32 simple flags or strict comparisons against literals,
  one at a time. It skips unresolved compound tests and conflicts
  that would require assuming multiple unrelated guards together. Repeated
  member reads can invoke getters, so use a local `const` to share their value.
  Unknown spreads and dynamic keys invalidate earlier evidence. An entry's
  `message` overrides the top-level message.
- optional top-level `message`: report text when the target has no `message`.
- `checkedPathPatterns` limits checking to matching files. An empty list checks
  every file, which is the default.
- `allowedPathPatterns` skips matching files. Invalid `/regex/` patterns never
  match. Use these lists or ordinary ESLint `files` globs for file scope.

A required property is present only when its key is statically visible and its
value is not definitely `undefined`. `undefined`, `void <expr>`, transparent
TypeScript wrappers around those values, and `const`/`let`/`var` bindings with
one initialization to a definitely undefined value and no later writes do not
satisfy `requiredProperties`. Other expressions stay accepted, including
unknown identifiers, calls, and parameters, even if they might be undefined at
runtime. `propertyMatch: "any"` still passes when at least one required
property has a non-definitely-undefined value; `"all"` fails when any required
property is missing or definitely undefined.

Object keys are read left to right. A later static key, including a static
computed key such as `["timeoutMs"]` or an expression-free template, replaces
an earlier one. Duplicate keys therefore use the later definition: a later
definite `undefined` fails, and a later present value passes. A spread does
not add keys and does not erase an earlier explicit key, so
`{ timeoutMs, ...rest }` still passes and `{ ...rest }` fails. A later
explicit key after a spread overwrites the earlier definition. Dynamic
computed keys are ignored. This is the same property check for imported,
global, and receiver targets.

A string or expression-free template member, an optional call, a comma callee,
and `.call` or a literal-array `.apply` are the same call. `.call` and
`.apply` shift the options argument. Optional calls (`createResponse?.()` and
`client.responses?.create()`) are
still calls. A missing argument, a non-object argument, a spread argument,
and a spread-only object all fail. Unknown identifiers, calls, and parameters
stay accepted even if they might be undefined at runtime.

A comma callee such as `(0, createResponse)()` is the same call. Global and
receiver selectors follow same-file immutable `const` aliases, including
`const alias = createResponse`, `const send = client.responses.create`, and
`const responses = client.responses`. Object destructuring through those aliases
also preserves the selected static path. A directly configured receiver path
keeps its lexical meaning even when its root has an opaque initializer.

They also follow a stable `const`, `let`, or `var` direct object destructure with
one initialization and no later writes: `const { createResponse: respond } =
globalThis` and `const { create: make } = client.responses`. Property defaults,
reassigned bindings, dynamic computed destructure keys, and nested patterns are
not followed. For example, with `const client = { responses: {} }`,
`const { create: make = fallback } = client.responses; make(input)` invokes
`fallback`, rather than the selected method. A literal computed key is
static, so `const { ["createResponse"]: respond } = globalThis` is followed.
A local binding, parameter, catch clause, class, or function with the global's
name shadows it, and so does a value import. A type-only import does not.
Ambient declarations do not count as shadowing. Receiver shape is the static
spelling, so a local named `client` still matches `client.responses`, including
an alias of that explicitly selected path. Dynamic members, call receivers,
private names, and `globalThis[name]()` stay unreported. Cross-file aliases such
as `import { make } from "./barrel.mjs"; make(input)` are not inferred, even if
the other file re-exports the global or selected receiver method. A parameter
default such as `function run({ createResponse } = globalThis)` is not inferred,
because the caller can pass another object.

Default imports match the exported name `default` and the local binding name,
including `import { default as local }`. Object destructure from a tracked namespace
import or CommonJS namespace binding is followed when the property name is
statically visible. CommonJS provenance supports `const`, `let`,
and `var` bindings only when their binding has one initialization and no later
writes. Parameter, catch, or function-name bindings that share a `var` name
are treated as unstable. A single `const alias = imported` is the same callee.
Injected members such as `deps.validateUrl()` are not. A default import is the
module object, so `import guard from "ssrf-guard/node"; guard.validateUrl(url)`
matches `validateUrl`. Computed CommonJS members and
destructuring keys must be string literals or expression-free template literals;
numeric keys are not coerced into export names. Top-level script `var`
bindings mutated through `globalThis` are unsupported.

A call is reported once per distinct requirement. That requirement is
`optionsPosition`, `propertyMatch`, the set of `requiredProperties`, and the
message (the target `message`, otherwise the top-level `message`). An imported
target and a receiver target that share it produce one finding. For example,
`import * as client from "agent"` followed by `client.create()` configured as
both `{ agent, create }` and receiver `client` is reported once. Two imported
targets whose globs both match the call, such as `ssrf-guard/node` and
`ssrf-guard/*`, also produce one finding. The default message names the
first match: imported targets in configuration order, then global targets,
then receiver targets. A second target is still reported when its
properties, `propertyMatch`, `optionsPosition`, or message differ.

## Fix

Pass an object literal at the configured argument position that includes the
required property names with values that are not definitely `undefined`.
Object spreads do not count as known keys. If an argument spread occurs at or
before the options position, pass the options as a separate argument at a
statically known position.

## Limits

A receiver method named `call` or `apply`, such as `client.apply(input)`, is that method. Forwarding stops at the first configured target, including a method named `call`
or `apply` reached after another forwarding step. Unmatched nested intrinsic
forwarding uses its explicit receiver, so `createResponse.call.call(other, null, input)`
uses `other` as its target.

An opaque `.apply` list or an argument spread at or before the configured position produces the missing-options finding on a recognized target. This also
applies to a spread in the literal array passed to `.apply`. A spread after the
options position leaves that position known.

Another file's re-export is not visible here. `import { check } from "./barrel.mjs"; check(url)` stays unreported when `barrel.mjs` is `export { validateUrl as check } from "ssrf-guard/node"` or `export * from "ssrf-guard/node"`. A parameter default such as `function run({ validateUrl } = guard)` is not judged, because the caller can pass a different object. `const check = (0, validateUrl)` is still `validateUrl`. `const check = validateUrl<string>` is still `validateUrl`. `import * as guard from "ssrf-guard/node"; const api = guard; api.validateUrl(url)` is still `validateUrl`.

## Suppression

```ts
import { validateUrl as checkUrl } from "ssrf-guard/node";
// no-mistakes-disable-next-line require-options-on-imported-call -- timeout is supplied by the reviewed wrapper
await checkUrl(url, wrapperOptions);
```

`no-mistakes-disable-line` and top-of-file `no-mistakes-disable-file` also
work, with or without the `no-mistakes/` prefix. Directive-looking string
literals do not suppress findings. Native ESLint suppression remains available:

```ts
import { validateUrl as checkUrl } from "ssrf-guard/node";
// eslint-disable-next-line no-mistakes/require-options-on-imported-call -- timeout is supplied by the reviewed wrapper
await checkUrl(url, wrapperOptions);
```

## Related rules

- [`async-call-disposition`](async-call-disposition.md) uses the same import
  provenance matcher for explicit promise handling.
- [`ts-no-const-aliases`](ts-no-const-aliases.md) bans `const` aliases that
  would otherwise hide the imported binding.
