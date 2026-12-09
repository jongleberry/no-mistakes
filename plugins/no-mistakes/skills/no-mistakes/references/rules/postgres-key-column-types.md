To enforce primary-key and foreign-key column types, configure the
`postgres-key-column-types` rule with a nonempty `allowedTypes` list and supply
live evidence (`--connection-env` / `connectionEnv`) or `schemaCatalogPath`. Add
`allowEnumTypes: true` only when enum keys are intentional. Exceptions use
reasoned allow entries for the exact `constraint:<table>.<constraint>` target;
stale targets are reported.
