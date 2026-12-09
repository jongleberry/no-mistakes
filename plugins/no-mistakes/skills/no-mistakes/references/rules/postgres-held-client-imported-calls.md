Enable `postgres-held-client-imported-calls` in `check` to report imported
repository helpers that query or connect on a held node-postgres pool inside a
configured transaction callback. Declare transaction callbacks under
`transactionHelpers` (`module`, `export`, `poolArgument`, `callbackArgument`)
and optional `extraModules`. See
the rule.
