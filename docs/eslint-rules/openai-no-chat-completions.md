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

An object rest binding such as `function card({ title, ...props }) {}` on an
unknown value stays quiet by itself. A later `props.chat.completions` access
still reports `unanalyzable`. A rest copy of a known SDK client or of its
`chat` member still reports at the binding.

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

## Related rules

- [`forbidden-member-chains`](forbidden-member-chains.md) bans a member path on every receiver, with no import binding.
- [`restricted-api-usage`](restricted-api-usage.md) bans configured import and call names.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/openai-no-chat-completions.md)
