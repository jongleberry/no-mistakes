# `no-mistakes react check`

Check React component trait assertions.

```sh
no-mistakes react check 'web/**/*.tsx' --assert-no-fetch --format json
```

Use this when a configured frontend root must keep server/data fetching out of
React component trees. A target is a file or a glob: root-relative, starting
with `./` or `../`, or absolute.

A component is checked together with the components it renders. Imports resolve as they do for `dependencies` and `dependents`: relative paths,
`.js` names for TypeScript sources, tsconfig `paths` and `baseUrl`, and
workspace package names, each with the tsconfig of the importing file. A dotted
name is part of the file name: `./Button.client` is `Button.client.tsx`, never
`Button.tsx`. An npm package, an alias with no target and `import type` are not
followed.

Without a target, all `.tsx`, `.ts`, `.jsx`, `.js`, `.mjs` and `.cjs` files are
read. JSX is allowed in the last three too. A file that cannot be read or
parsed is named on stderr, and violations in all other files are still listed:

| Unread file | Exit code |
| --- | --- |
| A target | 2, also when violations are listed |
| Only a component that a target renders | 1 with violations, otherwise 0 |

An exit code of 0 with a warning means that nothing was found in the files that
were read. Fix the named file before you take it as a pass.

Barrel files (`export ... from`) are not followed by this command: a component
imported through one is reported as the barrel file, with none of its traits or
fetches. So `--assert-no-fetch` passes even when that component fetches.

Key option: `--assert-no-fetch`.

With nothing to report and exit 0, `--format json` prints `[]` and `--format yml`
an empty list; the text formats print nothing. When a target cannot be read and
there is no violation to list, every format prints nothing and the command exits 2.

Node API: `reactCheck(options)` returns the violations, and rejects when a target
cannot be read. Set `includeDiagnostics: true` for
`{ findings, incompleteFiles }`, which does not reject for that.
