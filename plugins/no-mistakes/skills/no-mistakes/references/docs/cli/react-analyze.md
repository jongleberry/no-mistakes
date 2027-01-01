# `no-mistakes react analyze`

Analyze component traits for target globs.

```sh
no-mistakes react analyze 'web/**/*.tsx' --format json
```

Use this to learn whether components render children, call fetch, use context,
or expose other traits tracked by the analyzer. A target is a file or a glob:
root-relative, starting with `./` or `../`, or absolute.

`children`, `dependencies` and inherited traits follow imported components.
Imports resolve as they do for `dependencies` and `dependents`: relative paths,
`.js` names for TypeScript sources, tsconfig `paths` and `baseUrl`, and
workspace package names, each with the tsconfig of the importing file. A dotted
name is part of the file name: `./Button.client` is `Button.client.tsx`, never
`Button.tsx`. An npm package, an alias with no target and `import type` are not
followed.

A call to `render()` on a constructed instance counts even when the instance
passes through a local binding or helper. Check `inheritedFromChildren.incompleteFiles`
for unresolved calls. Constructing an instance alone runs its initializers and
constructor.

Without a target, all `.tsx`, `.ts`, `.jsx`, `.js`, `.mjs` and `.cjs` files are
read. JSX is allowed in the last three too. A file that cannot be read or
parsed does not end the command, and the exit code stays 0. It is named on
stderr, its own components are missing, and a component that renders it lists it
in `inheritedFromChildren.incompleteFiles`. Traits that are `false` there are
then not proven.

A child imported through a named re-export can list the barrel in
`children[].file` while its fetch still sets `inheritedFromChildren.hasFetch`.
With `export * from "./Leaf"`, the child can still appear in `children` while
its fetch is missing from inherited traits. If the signal is absent, check
the child directly before ruling out a fetch.

Node API: `reactAnalyze(options)` returns the components. Set
`includeDiagnostics: true` for `{ components, incompleteFiles }`.
