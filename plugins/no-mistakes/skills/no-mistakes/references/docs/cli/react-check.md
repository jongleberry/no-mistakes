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

Barrel files (`export ... from`) are not followed by this command: a component
imported through one is reported as the barrel file, with none of its traits or
fetches. So `--assert-no-fetch` passes even when that component fetches.

Key option: `--assert-no-fetch`.

With nothing to report, `--format json` prints `[]` and `--format yml` an empty
list; the text formats print nothing.

Node API: `reactCheck(options)`.
