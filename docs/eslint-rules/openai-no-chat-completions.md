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
dynamic import specifier, reports `unanalyzable` instead of passing silently;
static imports from another module stay quiet.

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
  absolute specifiers are never treated as that package and stay quiet. When
  options are given, `modules` must list at least one package. An options
  object without `modules`, or with an empty array, is a configuration error.
  Setting only the severity (`"error"`) is valid and reports nothing.
- `chain` is the member path, one property per entry. It defaults to
  `["chat", "completions"]`. A trailing call such as `.create()` may follow
  the path. A call in the middle (`client.chat().completions`) is that call's
  return value, not another member. `const chat = client.chat;
  chat.completions.create()` is the same path.
- `message` replaces the diagnostic. The default tells the reader to use the
  Responses API (`responses.create`) instead of the configured chain.

A static string key, a one-level `const` string key, optional chaining, and
`new SDK()` through a `const` alias are the same access. Object destructuring
that reads the path is the same access. A `for...of` object pattern is that
access when the iterable's elements are the SDK, and a member path on an
element (`[client.chat]`) stays part of that access. A local generator's
elements are the values it yields. A function that returns an array uses those
elements, including when that call is awaited. An awaited value this file
cannot trace is unknown. `yield*` is unknown. An iterable this file cannot
trace reports `unanalyzable`. A local array of other objects, or an iterable
traced to another library, stays quiet. An array pattern reads those elements, including
`const [{ chat: { completions } }] = [new OpenAI()]`. Logical and conditional
array bindings check both sides' elements, so `null ?? [new OpenAI()]` is
unknown and `[new OpenAI()] || [new OpenAI()]` is the SDK; local-only
branches stay quiet. An array pattern inside
a rest element reads those same elements, as in
`const [...[{ chat: { completions } }]] = [new OpenAI()]`. An object pattern
in that rest stays quiet. A `for...of` array pattern on an iterable this file
cannot trace is unknown. The same pattern on a known client stays quiet,
because it matches each element and does not read that client's `chat`.
An array of arrays is one level deeper, so
`for (const [{ chat }] of [[new OpenAI()]])` reads the inner client. A local
object in that inner array stays quiet. Another array level does the same, so
`for (const [[{ chat }]] of [[[new OpenAI()]]])` reads that client. A local
object at that depth stays quiet. An iterable this file cannot see at that
depth is unknown. An object property that holds an
array uses those elements, so
`const { clients: [{ chat }] } = { clients: [new OpenAI()] }` is the SDK.
An object pattern nested under an array parameter is unknown. `import OpenAI = require("openai")`,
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
is the same report. A rest element on a proper prefix of the path, such as
`const { ...rest } = client.chat`, reports `unanalyzable` for the same reason.
A rest of a local object stays quiet.

A value traced to a different bare package stays quiet, including a direct
`require("other-library")` call. A dynamic or shadowed `require` stays
unknown. A local `chat.completions` implementation stays quiet, including a
local function that returns one and a class that does not extend the SDK. A
property of a fresh object is that property's value, so
`{ client: new OpenAI() }` then `holder.client.chat.completions` is the SDK.
Nested destructuring reads that property, so
`const { client: { chat: { completions } } } = { client: new OpenAI() }` is
the SDK. A nested local object stays quiet. A numeric key is that decimal
string, so `{ 0: new OpenAI() }` then `const { 0: { chat: { completions } } }`
is the SDK.
A later assignment to that property, including a destructuring target such as
`({ client: holder.client } = { client: new OpenAI() })`, a getter, or a later
spread this file cannot see makes it unknown. A setter does not replace a
getter, so that read stays unknown. An earlier spread still loses to a later
own property. A spread of an arrow that returns an object uses that object, so
`...(() => ({ client: new OpenAI() }))()` is the SDK. Any other call spread,
and a spread from a value this file cannot see, is unknown.
`...(flag ? { client: new OpenAI() } : {})` is one of those spreads.
A primitive spread such as `...1` does not replace an earlier property.
A constructor that returns an object is that object, so `return new OpenAI()`
is the SDK. The class binding itself is not that instance.
`class Factory { constructor() { return new OpenAI(); } static chat = {} }`
then `new Factory()` is the SDK and `Factory.chat` is the static property.
A static local object stays quiet. A private static beside it stays quiet,
because a private name is not a public key. A static field replaces a static
method of the same name, so the read uses the field. A later write to that
static, on the class or on an alias of it, is unknown, including a write on a
superclass this class extends and a class with a `static` block. A static property this file cannot see,
including one inherited from the SDK, is unknown. A class expression used
as a value follows the same split. A class that extends a function uses
the object that function returns, so
`function Base() { return new OpenAI(); }` then `class Client extends Base`
is the SDK. A function with no body, such as `declare function getClient()`,
is unknown. A stable alias of that function or class (`const Alias = Factory`)
is the same value, including a chain of aliases. Constructing a property of a
local object or class (such as `new factories.Client()` or `new Holder.Client()`)
traces the selected function or class property, while external non-configured
package constructors stay quiet. An alias cycle is unknown.
A return the rule cannot
trace, a constructor that only sometimes returns, and a class that extends
itself are unknown. An object pattern on a function parameter is an unknown
receiver, with or without a default; the default is not the receiver. An
array parameter is checked the same way, including an object pattern nested
in it. A `catch` binding with a destructured path is unknown. A call
through a parameter is unknown even when the enclosing function returns the
SDK. A `let` binding that is written again is unknown, including a function
or class declaration that is assigned later and a rest binding that is
assigned later. A class that extends a binding written again is unknown.
An ordinary assignment (`client = new OpenAI()`) is the right-hand side. A
logical assignment (`client ||= {}`) can be either side, so it is unknown when
those differ. Calling the result of the chain
(`client.chat.completions.create.bind(receiver)(input)`) is still that chain.
A `yield` expression is the value passed to `next()`, so it is unknown.
Another file's exports are outside this file's scope, so static imports from
relative paths, subpath imports, `file:` specifiers, or absolute paths stay
quiet; cross-file tracing belongs in the CLI check. Dynamic or opaque
import and `require` specifiers still report `unanalyzable`.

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
