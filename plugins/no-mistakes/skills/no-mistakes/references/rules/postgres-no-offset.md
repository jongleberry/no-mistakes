`postgres-no-offset` at `low` supports literal SQL and bounded helper/builder
recovery; SQL-template interpolations in configured bind templates are values,
not SQL text. Unsupported shapes follow `unanalyzable`, and selected `.sql`
files retain their existing checks. See the
bounded helper contract.
