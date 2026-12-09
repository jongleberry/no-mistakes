For other statement policies, configure `postgres-sql-statement-policy` with
`bannedStatements`, `bannedSettings`, or `bannedClauses`. Use
`bannedClauses: [create-extension-version, drop-cascade]` to ban version pins
and cascading drops. `sqlInclude` selects raw SQL files.
See the statement policy.
