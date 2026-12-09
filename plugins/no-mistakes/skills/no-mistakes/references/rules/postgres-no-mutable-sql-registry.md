To catch cross-file SQL identifier registries and unbounded env/config/parameter
sources, enable `postgres-no-mutable-sql-registry` and
`postgres-no-unbounded-sql-identifier`. Inherit `importSpecifier` from
`projects.<name>.postgres` instead of restating it on the rule. They use
prepared import, value-flow, and embedded-SQL facts. Unknown provenance stays
silent.
See mutable SQL registries
and unbounded SQL identifiers.
`postgres-sql-fragment-escape` reports cross-file writes, rebinds, and namespace
escapes of exported trusted SQL const fragments and does not change the registry
rule. See SQL fragment escapes.
