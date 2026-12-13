# `no-mistakes/no-argv-main-guard`

<!-- cspell:ignore realpath -->

## Options

The rule is opt-in and has optional `message` for project-specific guidance.
Use ordinary ESLint `files` or oxlint override configuration for path scoping.

```js
{
  files: ['scripts/**/*.{mjs,mts}'],
  rules: {
    'no-mistakes/no-argv-main-guard': ['error', {
      message: 'Inject isMain or use import.meta.main for executable modules'
    }]
  }
}
```

The rule matches `===`, `!==`, `==`, and `!=` in either operand order, only when
one side is argv index 1 and the other is `import.meta.url`,
`import.meta.filename`, or global CommonJS `__filename`. Optional
`process.argv?.[1]` and `process.argv.at(1)` forms are recognized. Ordinary argv
reads, index 2, `slice(2)`, and comparisons to unrelated paths are not findings.
Decoded file URL prefixes accept exactly `file://` or `file:///`, ignoring case.
String concatenation and constant template substitutions before the single argv
substitution are folded, including direct `const` aliases of those string parts.
An empty string suffix in concatenation and `argv[1] ?? ""` preserve the identity.
Global `String(value)`, a zero-argument `.toString()` on a recognized identity
or on global `new URL(fileUrl)`, and global `new URL(fileUrl).href` are
transparent; shadowed `String` and `URL` bindings are unknown. String
`.concat(...)` folds like `+` on a direct call. `.call`, `.apply`, and comma
calls stay unknown because they replace that receiver. URL construction requires one argument that is
already a recognized file URL expression. Other prefixes, nonempty suffixes,
substitutions after argv (even empty ones), repeated argv substitutions, and
tagged templates are not classified as argv identities.

The global `process` and default/namespace imports or direct `const require`
bindings from `node:process` / `process` are recognized by binding identity.
Direct `const` aliases are followed only for simple identifiers, without writes,
with the initializer text preceding the read. No destructuring projection,
conditional alias, mutation analysis, or inter-file alias search is performed.
Classification follows at most 32 nested expression/alias steps; exhaustion is
unknown and produces no finding. Binding-write checks are memoized per file.

Global `Boolean` is transparent. Single-argument `fileURLToPath`,
`pathToFileURL` (including direct `.href`), `resolve`, and `realpathSync` wrappers
are recognized only from their corresponding Node `url`, `path`, and `fs`
imports or CommonJS bindings. Same-spelled local wrappers are not assumed
transparent. Transparent TypeScript assertions and optional chains are supported.

A named `argv` import, `import proc = require("node:process")`, `const { argv }` from `process` or `require("node:process")`, a static computed `argv` key, a string or expression-free template index, `.at` with a static `1`, a cast around `URL` or `import.meta.filename`, and `fileURLToPath.call` or a literal-array `.apply` are the same access.

## Fix

Use `import.meta.main` on a runtime that supports it, or inject an explicit
`isMain` decision from an entrypoint with a supported runtime-specific mechanism.
CommonJS and older Node runtimes need their own supported entrypoint check; do
not copy ESM syntax into them blindly. The rule has no automatic fix and does
not execute filesystem or symlink probes.

## Suppression

```ts
// no-mistakes-disable-next-line no-argv-main-guard -- intentionally test a legacy entrypoint
if (process.argv[1] === import.meta.filename) main();
```

Line and top-of-file forms (`no-mistakes-disable-line`,
`no-mistakes-disable-file`) are also supported. Directive-looking string literals
cannot suppress a finding. Standard ESLint suppressions also work in ESLint.
