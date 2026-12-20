# `no-mistakes server contracts`

Comparing client route references with server declarations exposes mismatches
between requested and available endpoints.

For NestJS handlers, a named `@Query("key")` from `@nestjs/common` declares
a query parameter, including when the import is aliased. A whole-object
`@Query()` supplies no static keys.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-contracts.md)
