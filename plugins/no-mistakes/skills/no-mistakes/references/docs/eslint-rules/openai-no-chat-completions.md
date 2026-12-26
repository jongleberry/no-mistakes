# `no-mistakes/openai-no-chat-completions`

## Why

OpenAI's Chat Completions API (`client.chat.completions`) and the Responses API
(`client.responses.create`) are different product surfaces. A codebase that has
adopted Responses still compiles if a new call uses Chat Completions, and the
two clients then diverge. This is a vendor preference, so the rule is opt-in:
it is not part of `configs.recommended` or `configs.strict`, and it checks
nothing until `modules` names the SDK package.

The rule resolves the receiver to a configured module. A same-named
`chat.completions` chain on a local object or on another library stays quiet.
A receiver this file cannot trace from in-file code, such as a parameter or a
dynamic import specifier, reports `unanalyzable`. Untouched static imports from
another module stay quiet. A write visible in this file can make an imported
iterable or one of its elements `unanalyzable`.

## Disallowed

```ts
import OpenAI from "openai";

const client = new OpenAI();
await client.chat.completions.create({
  model: "gpt-4.1",
  messages: [{ role: "user", content: "Summarize the refund policy" }],
});
```

```ts
import OpenAI from "openai";

function createClient() {
  return new OpenAI();
}

createClient().chat.completions.create({
  model: "gpt-4.1",
  messages: [{ role: "user", content: "Summarize the refund policy" }],
});
```

```ts
export function draftReply(client: {
  chat: { completions: { create(input: object): Promise<void> } };
}) {
  return client.chat.completions.create({
    model: "gpt-4.1",
    messages: [{ role: "user", content: "Summarize the refund policy" }],
  });
}
```

## Allowed

```ts
import OpenAI from "openai";

const client = new OpenAI();
await client.responses.create({
  model: "gpt-4.1",
  input: "Summarize the refund policy",
});
```

```ts
const transcript = {
  chat: { completions: { create() {} } },
};
transcript.chat.completions.create();
```

```ts
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic();
client.chat.completions.create();
```

## Options

```js
{
  files: ["src/**/*.{js,ts}"],
  rules: {
    "no-mistakes/openai-no-chat-completions": ["error", {
      modules: ["openai"],
      chain: ["chat", "completions"],
      message: "Use client.responses.create for this support reply.",
    }],
  },
}
```

- `modules` lists exact package specifiers whose default export, named
  exports, or namespace construct a client. Relative, subpath, `file:`, and
  absolute specifiers are never treated as that package. Imports from outside
  the configured SDK packages stay quiet unless an in-file write invalidates
  their iterable provenance. When options are given, `modules` must list at
  least one package. An options object without `modules` or with an empty
  array is a configuration error. Setting only the severity (`"error"`) is
  valid and reports nothing.
- `chain` is the member path, one property per entry. It defaults to
  `["chat", "completions"]`. A trailing call such as `.create()` may follow
  the path. A call in the middle (`client.chat().completions`) is that call's
  return value, not another member. `const chat = client.chat;
  chat.completions.create()` is the same path.
- `message` replaces the diagnostic. For the default `chat.completions` chain,
  the diagnostic recommends the Responses API (`responses.create`). For a custom
  chain, it asks the reader to remove the access or use the project's approved
  alternative.

A static string key, a one-level `const` string key, optional chaining, and
`new SDK()` through a `const` alias are the same access. Object destructuring
that reads the path is the same access. A `for...of` object pattern is that
access when a literal array's elements are the SDK, and a member path on an
element (`[client.chat]`) stays part of that access. A local array of other
objects, or a direct member iterable traced to another external library
(`new Anthropic().clients`), stays quiet. Deeper iterables that this rule does not
trace — generators, array-returning helpers, member arrays on local objects
(`box.clients`), and unknown iterables — report `unanalyzable`. An array pattern
reads array elements, including
`const [{ chat: { completions } }] = [new OpenAI()]`. Logical and conditional
array bindings check both sides' elements, so `null ?? [new OpenAI()]` is
unknown and `[new OpenAI()] || [new OpenAI()]` is the SDK; local-only
branches stay quiet. A `for...of` array pattern on an iterable this file
cannot trace is unknown. The same pattern on a known client stays quiet,
because it matches each element and does not read that client's `chat`.
`for...of` unwraps literal nested arrays by position, so
`for (const [{ chat }] of [[new OpenAI()]])` and deeper literal rows
(`for (const [[{ chat }]] of [[[new OpenAI()]]])`) read the inner client, and
for sibling patterns in literal rows, each pattern uses the element at its own
position across the rows (`for (const [[ignored], [{ chat }]] of [[[{}], [new OpenAI()]]])`
traces `chat` to the second element). A local sibling stays quiet, a sibling
whose element is unknown reports `unanalyzable` when its pattern could read the
configured chain, and an object pattern nested under an array parameter reports
`unanalyzable`. `import OpenAI = require("openai")`,
`require("openai")`, and `await import("openai")` are the same module when
the specifier is listed. A named export keeps that name, so
`import { chat } from "openai"` starts at `chat`. The default export stays
the client root.

A dynamic property that could complete the path reports `unanalyzable` when
the receiver is the SDK or is unknown. An unknown receiver whose visible
tail is `completions` (for example `client.completions.create()` when `client`
is a parameter) also reports `unanalyzable`, because the missing head might
be `chat`. A dynamic member after that tail (`chat.completions[method]()`)
is the same report. Destructuring that tail (`const { completions } = chat`)
or using a computed key in destructuring (`const { [key]: { chat: { completions } } } = source`)
is the same report. A rest binding on an unknown value stays quiet when no part
of the configured path is visible, as in `function card({ title, ...props }) {}`.
A later `props.chat.completions` access still reports `unanalyzable`.
A rest copy of a known SDK client or a prefix such as `client.chat` still
reports `unanalyzable` at the binding.

A value traced to a different bare package stays quiet, including a direct
`require("other-library")` call or `new` on an external package export. A
dynamic or shadowed `require` stays unknown. A local `chat.completions`
implementation stays quiet, including a local function that returns one (called
without `new`) and a class that does not extend the SDK. A property of a fresh
object literal is that property's value, so
`{ client: new OpenAI() }` then `holder.client.chat.completions` is the SDK.
Nested destructuring reads that property, so
`const { client: { chat: { completions } } } = { client: new OpenAI() }` is
the SDK. A nested local object stays quiet. A numeric or BigInt literal key is
its string form, so `{ 0: new OpenAI() }` then `const { 0: { chat: { completions } } }`
is the SDK.
A static index selects its element from a literal array, so
`const clients = [new OpenAI()]; clients[0].chat.completions.create()` reports
the SDK chain. An assignment, `delete`, `++`/`--` update, `.length` write, or
in-place mutator call (`reverse`, `sort`, `splice`, `shift`, `unshift`, `fill`,
`copyWithin`, `push`, `pop`) on the array or selected element (or a dynamic index)
makes the origin unknown when the write can be traced to that array. Writes
through an object property that holds the array can escape this tracking.
A write to a different index leaves the selected origin intact, and selecting a
local element stays quiet. A spread at or before the selected index makes the
origin unknown because it can shift the elements that follow it.

Deeper object and class shapes are not traced and report `unanalyzable` when a
call looks like the configured path (use direct local shapes such as
`const client = new OpenAI(); client.responses.create(...)` instead):
a later write to that property (an assignment, `delete`, or `++`/`--`, including
a destructuring target such as `({ client: holder.client } = { client: new OpenAI() })`
or a write through an alias such as `const { box: nested } = holder; nested.client = ...`),
a getter or setter, an object spread (`{ ...other }`), a class with an explicit
constructor `return`, a class's own static properties, constructing a non-class
function or member property with `new` (`new factories.Client()` or
`new Holder.Client()`), or deeper local alias chains than the rule traces.
A function with no body, such as `declare function getClient()`, is unknown. A
stable alias of a function or class (`const Alias = Client`) follows the same
binding, while alias cycles are unknown. An object pattern on a function
parameter is an unknown receiver, with or without a default; the default is not
the receiver. An array parameter is checked the same way, including an object
pattern nested in it. For a local initializer such as `first ?? second`, the
rule skips an SDK default when the result is known to be defined and reports
`unanalyzable` when either the initializer or the default may supply the client.
An opaque call or getter can leave a default unresolved, including defaults
nested in a property returned by the getter.
A `catch` binding with a destructured path is unknown. A
call through a parameter is unknown even when the enclosing function returns the
SDK. A `let` binding that is written again is unknown, including a function or
class declaration that is assigned later and a rest binding that is assigned
later. A class that extends a binding written again is unknown.
An ordinary assignment (`client = new OpenAI()`) is the right-hand side. A
logical assignment (`client ||= {}`) can be either side, so it is unknown when
those differ. Calling the result of the chain
(`client.chat.completions.create.bind(receiver)(input)`) is still that chain.
A `yield` expression is the value passed to `next()`, so it is unknown.
Another file's exports are outside this file's scope, so static imports from
relative paths, subpath imports, `file:` specifiers, or absolute paths stay
quiet when the file leaves their iterable provenance intact. This includes
loops over properties of static CommonJS imports. The Rust CLI does not
currently enforce Chat Completions calls through clients imported from another
file. Dynamic or opaque import and `require` specifiers still report
`unanalyzable`.

## Fix

Call `client.responses.create` (or the project's Responses wrapper) instead of
`client.chat.completions`. There is no autofix: the request body shape
changes with the API.

## Suppression

```ts
// no-mistakes-disable-next-line openai-no-chat-completions -- this worker still owns the Chat Completions migration
await client.chat.completions.create({ model: "gpt-4.1", messages });
```

`no-mistakes-disable-line` and a leading `no-mistakes-disable-file` also work.
A string that only looks like a directive does not suppress the finding.

## Related rules

- [`forbidden-member-chains`](forbidden-member-chains.md) bans a member path on every receiver, with no import binding.
- [`restricted-api-usage`](restricted-api-usage.md) bans configured import and call names.
