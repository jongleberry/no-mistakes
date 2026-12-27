# `no-mistakes/forbidden-member-chains`

## Why

Some policies ban a member path no matter which receiver it hangs off, and
whether or not the path is called. Call selectors only see invocations, and an
exact callee spelling changes with every receiver. This rule matches the static
chain itself, including a `*` wildcard for a leading receiver or a middle
segment (such as `caches.*.delete`). Names, wildcards, mutation-only mode, and
messages all come from configuration. The rule does not hardcode an API and
does not read a call graph.

In a map-heavy scope, a wildcard rule can require a statically known suffix.
For example, it can flag `factory().items.add()` while allowing
`registry.items[key]` when the key is unknown. By default, the rule also
reports uncertainty for that lookup because `items` matches.

## Disallowed

```ts
records.entry;
records.entry();
caches.bucket.delete(id);
other.panel.open;
other.panel['open']();
new other.drawer.toggle();
const { open } = other.panel;
const { open: show } = other.panel;
const { panel: { open } } = other;
function f(records) {
  return records.entry;
}
const method = "open";
other.panel[method];
declare const unbound: string;
other.panel[unbound];
const { [unbound]: opened } = other.panel;
```

With `mode: "mutation"` configured on `process.env`:

```ts
process.env.MODE = "test";
delete process.env.MODE;
Object.assign(process.env, { MODE: "test" });
```

## Allowed

```tsx
records.entries;
panel.open;
other.panel.close;
const label = "other.panel.open";
// comment mentioning other.panel.open is not a member access
const { close } = other.panel;
const { open } = panel;
const { ["open"]: show } = other.panel;
function f(records) {
  return records.entries;
}
<Panel.Open />;
```

With `mode: "mutation"` configured on `process.env`, reads remain allowed (under
the default `mode: "all"`, `process.env` reads are disallowed):

```ts
process.env.MODE;
const { MODE } = process.env;
```

## Related rules

- [`restricted-api-usage`](restricted-api-usage.md) has opt-in lexical selectors
  for bare references, declarations, literal object keys, and constructor arity
  when only a name, not a member path, is forbidden.
- [`forbidden-calls`](../rules/forbidden-calls.md) bans calls through the
  prepared call graph. It does not see a member read that is not a call.
- [`no-banned-import-outside-allowed-paths`](no-banned-import-outside-allowed-paths.md)
  restricts where a module may be imported.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/forbidden-member-chains.md)
