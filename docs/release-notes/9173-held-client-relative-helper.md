---
section: checks
---

### Held PostgreSQL clients follow a package helper imported by path

[Held PostgreSQL clients](../rules/postgres-held-client-imported-calls.md) now
follows a `transactionHelpers` or `transactionFactories` entry that names a
package when the helper is imported by a relative path, or called in its own
file. An external call or a pool query while that client is held used to pass,
so `check` can go from exit 0 to exit 1. Move the call, use the client that is
given, or release it first.
