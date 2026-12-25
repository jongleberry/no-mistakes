---
section: checks
---

### `query-reached-per-item` reports a call through a table indexed at run time

[`query-reached-per-item`](../rules/query-reached-per-item.md) dropped a per-item
call such as `for (const id of ids) await loaders[kind](id)` without a message. It
now reads `loaders` and reports the call through `options.unanalyzable` when a
member reaches a configured sink or cannot be read, so a check that passed can now
exit 1. `stores[kind].load(id)` is reported when `load` of one of the stores does.

- These stay quiet: loops over a finite list, such as `Object.keys(loaders)` with
  `loaders` annotated as a `Record` of literal keys, chunk loops, keyset pages,
  tables whose members are all clean, and objects of a package that no effect
  names, such as `const app = express()`, imported or loaded with `require`.
- To fix a call, name the function or batch the call.
- To accept one, add an `allow` entry with `callee: loaders[kind]`, or list a
  batch helper in `batchFunctions`.
- `unanalyzable: ignore` turns these reports off.

The
[saved example](../../test-cases/rules/query-reached-per-item/table-calls/policy/src/reported.ts)
shows the reported forms.
