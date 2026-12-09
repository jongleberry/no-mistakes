To keep catalog-resolved UUID columns bare in WHERE, JOIN ON, and HAVING, use
`postgres-no-transformed-uuid-predicates` with `schemaCatalogPath`. It rejects
column-side casts and functions while allowing parameter casts and precomputed
bounds. Literal SQL supports `effort: low`; see the rule's
analysis contract.
