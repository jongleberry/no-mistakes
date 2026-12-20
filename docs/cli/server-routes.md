# `no-mistakes server routes`

The inventory lists routes the analyzer can identify from server registrations.
It makes the exposed endpoint surface available for review.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-routes.md)

A NestJS controller can expose the same handler under several paths. For a
locally bootstrapped module, a global prefix and URI version precede each
controller path. The handler keeps its query keys on every path. Fastify
route objects in inline plugins inherit the registration prefix, so callers
can match the public endpoint without adding an unmounted alias.
