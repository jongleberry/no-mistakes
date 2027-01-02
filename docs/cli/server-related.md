# `no-mistakes server related`

The report identifies files related through server route edges, including
relationships that direct imports alone cannot explain.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-related.md)

A configured HTTP client can be the only connection between a hook or a
server component and its handler. The report uses the same resolved calls
and route matching as the dependency graph. Each client edge retains the
HTTP method, resolved path and line of each configured call in `calls`,
including when traversal reverses the edge. An unreadable URL produces a
warning at the call site because the caller list may be incomplete. Edges from
TypeScript client paths whose HTTP method or dynamic path affix cannot be
proven carry `uncertain: true` in JSON output (non-TypeScript clients such as
Python, Ruby, Elixir, Go, Rust, PHP, Java, Kotlin, C#, Dart, and Swift are not
marked uncertain). Navigations (`href`, `to`,
`router.push`/`replace`/`prefetch`, and redirects) do not link to suffixed
server routes when a configured page matches with certainty; requests keep
every possible matching route.

An empty list means no known callers in scope. A project without helper
declarations may use only native fetch, so absent declarations alone do
not produce a warning. Ordinary tests remain outside the production
client inventory.
