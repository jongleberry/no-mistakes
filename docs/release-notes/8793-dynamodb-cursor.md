---
section: migration
---

- [`dynamodb-access-safety`](../rules/dynamodb-access-safety.md) no longer reports
  dropped pagination when TypeScript returns the continuation key in another
  form, such as encoded as a cursor. Delete a `dynamodb-access-safety` disable
  comment on such a read. The comment is now unused, which is an
  `unused-disable-directive` advisory, and with `baselineRatchet` `check` exits 1.
