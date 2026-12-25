---
section: checks
---

### `postgres-no-external-call-while-holding-client` can stop reporting after a configured transaction end helper

The ESLint rule no longer treats a transaction as held after an awaited call to
an imported function listed in the new `transactionEndHelpers` option. An entry
names the function by `module` and `export`; `transactionArgument` selects the
argument that receives the transaction and defaults to `0`. Configure it only
when the function commits or rolls back that transaction on every return path
before its promise resolves. A call whose promise is not awaited still leaves
the transaction held, and the rule still does not read the helper's file. See
[the rule reference](../eslint-rules/postgres-no-external-call-while-holding-client.md).
