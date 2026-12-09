For `vite-optimize-deps-nested-imports`, set required `configFiles` and `packages`.
Optional `includeSources` reads a static `parent > child` array from a named export,
including an `as const` or `satisfies` wrapper and `export { name }` of a top-level
const. A subpath import matches that
exact specifier. A Node built-in still matches by package name.
Optional `ignorePackages` skips uncovered imports of those package names. A chain
`a > b > c` is checked one step at a time. See the
rule reference.
