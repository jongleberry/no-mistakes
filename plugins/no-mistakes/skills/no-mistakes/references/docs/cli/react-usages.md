# `no-mistakes react usages`

Map where a React component is used before changing its API. Given a component
file (or a specific exported symbol), it reports every JSX callsite that renders
it, the props passed at each site, the stories and tests that import it, and the
prop type names the component file exports.

```sh
no-mistakes react usages app/components/button.tsx#Button --format json
```

## Target

The first argument is the component to look up:

- `app/components/button.tsx` — match every exported component in the file.
- `app/components/button.tsx#Button` — match only the `Button` export. Use
  `#default` to target a default export.

The path is resolved relative to `--root`.

## Helper parameters

For `function preview(View = Lamp) { return <View lit /> }`, both
`preview()` and `preview(Lamp)` point to the same JSX site. A call with
`preview(Shade)` contributes that site to `Shade`. Only direct same-file
calls to function declarations or constant functions are followed. Use a
component identifier that resolves to an import or a local export. An omitted
argument or global `undefined` selects the default. An unknown argument or
a spread that could change its position gives no evidence for a default.

## Which imports count

Imports resolve as they do for `dependencies` and `dependents`: relative paths,
`.js` names for TypeScript sources, tsconfig `paths` and `baseUrl`, and
workspace package names, each with the tsconfig of the importing file. A dotted
name is part of the file name: `./Button.client` is `Button.client.tsx`, never
`Button.tsx`.

Barrel files are followed, through `export { X } from`, `export * from`, and an
import that is exported again. Type-only re-exports (`export type { X } from`,
`export type * from`, and re-exports of `import type` bindings) are not
followed, and a type-only export does not hide a later runtime `export * from`
of the same name. A barrel can also be the target. When a barrel
exports a namespace by name (`export * as ui from`), `<ui.Button>` counts for
`Button` and `<ui.Card>` does not.

Query the wrapper export or the export it loads to see its render sites.
The query recognizes imports of `next/dynamic` and React's `lazy`, including
aliases and `React.lazy`. It follows direct imports, async member selections,
`.then` selections (including destructuring and default objects) and Next.js
`{ loader }` options. The loader can be an inline function or an unmodified
function binding in the same file. Exporting or calling that function to
preload the module does not change which JSX sites count. A local
`Promise.resolve(Panel)` renders `Panel`.

Inspect `incompleteFiles` for `missing-facts` before relying on the list.
Fixed candidate modules use normal import and barrel resolution. A computed
import can reach any target. An opaque loader without identifiable sources
is reported for its wrapper or defining file. A loader imported from another
file stays uncertain for that source and its re-exports. A trailing `.catch()`
or rejection handler in `.then(onLoad, onError)` keeps the known success use and
reports the fallback separately when relevant.

A scanned file, or a barrel that an import reaches, can fail to be read or
parsed. The report then lists it in `incompleteFiles` and the CLI adds a warning
on stderr, because callsites behind that file are missing. A target that the scan
leaves out is listed only when prop types are asked for and none can be read,
because `propTypes` is then empty without proof. The exit code stays 0. Fix the
file before you rely on the list.

`.js`, `.mjs` and `.cjs` files may contain JSX. A component that a file gets from
`require()` is not followed, so such a callsite is not listed.

An import that resolves to no file is not listed. The `diagnostics` of
`dependents <file> --format json` say when a tsconfig setup leaves an alias
unresolved, for example `ambiguous-ownership`.

The Node API `tsconfig` option forces one tsconfig for every importing file, and
a missing or invalid file rejects the call. The CLI has no flag for it.

## Options

- `--scan <glob>` (repeatable) — limit which files are scanned for callsites.
  A file or a glob: root-relative, starting with `./` or `../`, or absolute.
  Defaults to the same files as `react analyze`: `.tsx`, `.ts`, `.jsx`, `.js`,
  `.mjs` and `.cjs` under the root, falling back to the configured
  `frontendRoot`.
- `--include stories,tests,props` — emit only the named sections. Callsites are
  always included. Omit the flag to emit every section.
- `--format json|yml|md|paths|human` — `paths` prints the deduplicated callsite,
  story, and test file paths for command substitution.

## Output

```json
{
  "target": { "file": "app/components/button.tsx", "symbol": "Button" },
  "callsites": [
    {
      "file": "app/pages/home.tsx",
      "line": 4,
      "component": "Button",
      "props": ["variant", "onClick"],
      "hasSpread": false
    }
  ],
  "stories": ["app/components/button.stories.tsx"],
  "tests": ["app/components/button.test.tsx"],
  "propTypes": ["ButtonProps", "ButtonVariant"]
}
```

- `component` is the export name in the module the callsite's file imports from,
  so a barrel that renames an export reports the new name. Through a namespace,
  it is the member: `Button` for `<ui.Button>`.
- `props` lists the named JSX attributes passed at the callsite, in source order.
- `hasSpread` is `true` when the callsite spreads props (`{...rest}`), so `props`
  may be incomplete.
- `stories` / `tests` list files that import the target, classified by filename
  (`*.stories.*`, `*.test.*` / `*.spec.*`).
- `target.fetches` lists direct render requests when the target identifies one
  component. This field accompanies `props` and is included by default.
  Use `path#Symbol` to select one export from several. For a barrel, fetches
  follow the selected export to its declaration. The target keeps the public name.
- `incompleteFiles` names unread files and callbacks whose timing is unknown.
  For `missing-facts` on a selected export, check the spelling and follow the
  re-exports for unresolved paths, cycles or conflicting star exports.
  Each entry has `file`, `reason` (`parse-error`, `operational-error` or
  `missing-facts`) and `message`.
- Each section is omitted when not requested via `--include`.

Node API: `reactUsages({ target, ... })`.
