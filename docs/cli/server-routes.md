# `no-mistakes server routes`

The inventory lists routes the analyzer can identify from server registrations.
It makes the exposed endpoint surface available for review.

A computed `Bun.serve` route key such as `["/api/" + segment]` produces a
warning with the file and line when its path cannot be determined. Static
siblings remain in the inventory. A disabled route with value `false` adds
neither a route nor a warning.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-routes.md)

A NestJS controller can expose the same handler under several paths. For a
locally bootstrapped module, a global prefix and URI version precede each
controller path. The handler keeps its query keys on every path. Fastify
route objects in inline plugins inherit the registration prefix, so callers
can match the public endpoint without adding an unmounted alias.

Hono registrations chained from the constructor keep their mount path and
the line of each verb. A lookup such as `params.get("color")` on a
`URLSearchParams` instance does not declare an endpoint.
