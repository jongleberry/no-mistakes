# `no-mistakes server routes`

The inventory lists routes the analyzer can identify from server registrations.
It makes the exposed endpoint surface available for review.

A computed `Bun.serve` route key such as `["/api/" + segment]` produces a
warning with the file and line when its path cannot be determined. Static
siblings remain in the inventory. A disabled route with value `false` adds
neither a route nor a warning.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-routes.md)
