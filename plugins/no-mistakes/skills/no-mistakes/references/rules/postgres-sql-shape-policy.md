To ban SQL sleeps or another configured function family, enable
`postgres-sql-shape-policy` with `bannedShapes: [banned-function-call]` and a
nonempty `shapeOptions.bannedFunctionCall.functions` list. Calls in expressions,
CTEs, subqueries, and recoverable PL/pgSQL bodies use the same prepared facts.
Configure `trustedSqlTags` for custom named SQL tag imports. See
shape policy.
