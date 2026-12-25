---
section: checks
---

### Assigned Go requests while a PostgreSQL connection is held

- [Held PostgreSQL clients](../rules/postgres-held-client-imported-calls.md#go-requests-whose-result-is-assigned)
  can now report a Go request whose result is assigned, such as
  `resp, err := http.Get(url)`, while a connection is held. Only the same call
  without an assignment was reported. In a goroutine that starts while the
  connection is held, such a request is `unanalyzable`. These need `net/http` in
  `externalModules`. With or without it, `go start()()` now reports what `start`
  does, because `start` runs before the goroutine. Release the connection before
  the request. A Go request after a call that receives the connection is now
  quiet when a function of the package releases it once with no condition, or
  with `defer`, and `unanalyzable` when that cannot be read, also for a bare
  request that was reported before, or when the checkout is stored in a field or
  inside an `if` with a non-plain or non-adjacent error check. A helper in the
  same file that makes its request before the release is still reported; one in
  another file is not. The
  [saved example](../../test-cases/rules/postgres-held-client-imported-calls/fixture/go-assigned-requests/notify.go)
  marks each reported line.
