# `no-mistakes/restricted-api-usage`

## Why

A runtime wrapper can make an otherwise valid library API unsafe. Ban selected
value imports before they become reachable, and optionally ban explicitly named
calls anywhere in the configured files. This is an opt-in file-local rule with
no built-in sources or API names. ESLint and Oxlint use the same implementation.

## Disallowed

```ts
import { paginateEntries as pages } from "@example/client";
import * as client from "@example/client";
pages();
client.paginateEntries();
export { paginateEntries as exportedPages } from "@example/client";
export * from "@example/client";
const { paginateEntries: entries } = client;
const alias = client.paginateEntries;
await import("@example/client");
require("@example/client");
other.paginateEntries();
paginateEntries();
```

## Allowed

```ts
import { ListEntriesCommand } from "@example/client";
import type { paginateEntries } from "@example/client";
function paginate(items: string[]) {
  return items;
}
paginate([]);
client.send(new ListEntriesCommand({ cursor }));
```

## Related rules

- [`no-banned-import-outside-allowed-paths`](no-banned-import-outside-allowed-paths.md)
  restricts reachable uses of exact capability names outside allowed paths.
- [`forbidden-member-chains`](forbidden-member-chains.md) restricts static access
  paths, including reads rather than only calls.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/restricted-api-usage.md)
