# `no-mistakes server`

Server analysis relates endpoint declarations to their handlers and consumers.
The resulting graph helps explain the reach of a route change.

| Topic | Outcome |
| --- | --- |
| [server contracts](server-contracts.md) | Comparing client route references with server declarations exposes mismatches between requested and available endpoints. |
| [server edges](server-edges.md) | Route edges show how server registrations connect to source files. |
| [server related](server-related.md) | The report identifies files related through server route edges, including relationships that direct imports alone cannot explain. |
| [server routes](server-routes.md) | The inventory lists routes the analyzer can identify from server registrations. |

Every subcommand accepts the same explicit configuration file as `check`, so a
query and the check that found a problem describe the same project.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server.md)
