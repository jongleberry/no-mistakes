# `no-mistakes exports-of`

The export inventory pairs named exports with their importers. It shows which
consumers a change to each exported name could affect.

For TypeScript, each caller's nested `baseUrl` and effective `paths` determine
which export it imports. A mapping can reach outside that directory.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/exports-of.md)
