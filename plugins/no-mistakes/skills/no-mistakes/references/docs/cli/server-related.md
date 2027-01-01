# `no-mistakes server related`

Print files related through server route edges.

```sh
no-mistakes server related src/routes/users.mts --direction both --format paths
```

Use this to connect mounted routers, route modules, server entrypoints, direct
client calls, and calls through local or imported route helpers via the
normalized route node. An input is a file or a route. A file may be
root-relative, start with `./` or `../`, or be absolute. A file that does not
exist (and is not a route filter or deleted file known to Git) is an error with
exit code 2. See [paths that do not exist](README.md#paths-that-do-not-exist).

Key option: `--direction deps|dependents|both`.

Node API: `serverRouteRelated(options)`.

Check `client-call` edges for `calls`. Each configured helper site has a
line, method and resolved path. Check diagnostics for unreadable URLs.
If wrappers are missing, verify the exact import specifier and export in
[HTTP client helpers](../configuration/tests.md#http-client-helpers).
