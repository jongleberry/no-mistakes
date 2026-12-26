# `no-mistakes server routes`

List extracted server routes, including configured language HTTP
registrations (Django, Flask, FastAPI, Go, Rails, Laravel static resource
forms, Symfony, Rust, ASP.NET, Spring Java/Kotlin, Phoenix verb literals and
`resources` macros) and Remix file-based route modules under `type: remix` project roots
(`app/routes/users.$id.tsx` → `/users/:id`). Remix is not a Playwright
frontend app: this index does not change Next.js coverage or fetches.

```sh
no-mistakes server routes --format json
no-mistakes server routes /api/users --format human
```

Use this to confirm static route ownership without starting the server. An
argument is a route or a file. A file may be root-relative, start with `./` or
`../`, or be absolute. A file that does not exist (and is not a route filter
or deleted file known to Git) is an error with exit code 2. See
[paths that do not exist](README.md#paths-that-do-not-exist). The reported `route` and `rawPath` values keep their
existing normalization for optional and repeating parameters. In `server edges`
and `server contracts`, client matching uses the complete route pattern for
optional and repeating parameters (`:name?`, `:name*`, `:name+`), while the
reported `route` stays normalized.

Node APIs: `serverRoutes(options)` and `serverRouteList(options)`.

For NestJS, keep the controller, module and top-level bootstrap together for
static mounting. Use literal controller paths and an explicit
`VersioningType.URI` with `@Version`. Fastify supports inline registration
callbacks with a literal prefix and `route({ method, url, handler })`.
Inspect `serverRoutes().diagnostics` for unresolved registrations.
Client edges include default Axios imports with literal request options and
`fetch(new URL("/path", location.origin))`.

For Hono, bind the constructor chain to a variable or export it as the
default. For example, `export const birds = new Hono().get("/owls", list)`
mounted with `new Hono().route("/park", birds)` exposes `/park/owls` when
the parent chain is also bound or default-exported.
