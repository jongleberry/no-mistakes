# `require-storybook-stories`

Requires selected exported components to be covered by Storybook stories.

A function whose own returns are all literal `null` has no visual state to
show. For example, a component that runs an effect and returns `null` needs
no story. Returns inside callbacks belong to the callback. A component that
returns `null` when hidden and `<aside />` otherwise still needs coverage.

The null-only exemption applies to inline functions wrapped in `memo` or
`forwardRef` imported from `react`, including `React.memo(() => null)`.
A same-named wrapper from another package still needs a story.
The rule keeps expressions it cannot prove are null, such as `return render()`.

An export made by a custom wrapper counts as a component when the wrapper is in
the same file or is imported from this repository (including through a namespace
import such as `hocs.withSession(AccountView)`), and its code returns a
function or class component: `withSession(AccountView)`, or
`withTheme('dark')(ProfileView)` for a wrapper that is called twice. When the
wrapper's code is not in the repository, as with `observer(MenuView)`,
`observer(views.Menu)`, or a wrapper around an already wrapped component such as
`observer(Card)`, or does not show what it returns, and an argument is a
component, the export follows `options.unanalyzable` unless a story covers it.

A compound component, `Object.assign(CardRoot, { Header })`, is a component when
`CardRoot` is one in the same file. When `CardRoot` is imported, the export
follows `options.unanalyzable`.

These exports are not selected:

- a call without a component argument, as in `makeTable({ columns: 2 })`
- a list of elements, such as `fields.map((field) => <th key={field} />)`, or
  one built with `flatMap` or `Array.from`
- the result of `createContext` imported from `react`
- a tagged template, such as ``styled(Card)`...` ``, which is not read

```yaml
projects:
  web:
    root: web
rules:
  - rule: require-storybook-stories
    projects: [web]
    options:
      stories: ["stories/**/*.stories.tsx"]
      includeAllReactNamedExports: true
      exclude: ["app/generated/**"]
```

Counterexample: exporting `UserCard` without a reachable story importing it or a
parent that renders it.

A story's own import and a rendered child are followed to the file that defines
the component, through a relative import, a tsconfig `paths` alias, a workspace
package, or a barrel file that re-exports it. A component from an installed
library is ignored.

`import()` in a story counts like a static import when the code shows which
name it takes:

- `const { Badge } = await import('@acme/ui')`
- `(await import('@acme/ui')).Badge`
- `import('@acme/ui').then((ui) => <ui.Badge />)`, or `ui.Badge`
- `const ui = await import('@acme/ui')`, then `ui.Badge` or `<ui.Badge />`
- React's `lazy`, which takes the default export, with a callback that returns
  the `import()`: `() => import(…)`, `async () => await import(…)`, or a block
  whose only statement is that `return`

These cover nothing: a bare `import('@acme/ui')`, a module object that is only
passed on or destructured later (`const { Badge } = ui`), a computed read
(`ui['Badge']`), a `lazy` callback that does more than return,
`vi.mock('@acme/ui')`, and a name that the package does not export. To fix a
finding for a component loaded that way, import it by name in the story.

A story that another story loads with `import()`, and takes a name from, is
followed like one in an `import` statement. That includes a `.stories.` or
`.story.` file outside the `stories` globs, and findings in that file, such as
an ambiguous namespace import, are then reported.

Fix: add a story, render through a covered parent, allow colocated tests where
configured, or exclude the component.

## Why and when

Use this rule for component libraries where exported UI is expected to have an
interactive, reviewable Storybook scenario before it is consumed by the app.

## What it catches/requires

Each selected exported component must be reachable from a configured story or
an allowed covered parent. Generated components and intentionally ineligible
exports should be excluded explicitly. Only components in `.tsx` and `.jsx` files
are selected. A component in a `.js` file is not checked, even when `include` names
the file; rename it to `.jsx` to check it.

### Incomplete analysis

The shared `unanalyzable` policy controls explicitly included TSX/JSX files
whose prepared TypeScript facts contain a parse error. Such a file produces one
file-level `unanalyzable` diagnostic at line 1; the rule does not guess which
components the file exports or report missing stories for them. This check
applies only when the file matches `options.include`. A file considered only
through `includeAllReactNamedExports` or `includeAllReactDefaultExports` does
not produce this diagnostic.

For example, an included `UserCard.tsx` containing the incomplete declaration
`export function UserCard() { return <article>` is reported as unanalyzable.

The shared `unanalyzable` policy defaults to `report`; rule-level
`options.unanalyzable` overrides the top-level `unanalyzable` setting
(configuration). `report` places
the diagnostic among failing findings, `advise` places it among advisories,
and `ignore` omits it. Project scope, test-file exclusions,
`ignoreIndexAndPrivateFiles`, `exclude`, generic rule filters, `allowFiles`,
and file suppression continue to apply. The diagnostic is suppressed by
`no-mistakes-disable-file require-storybook-stories` or
`no-mistakes-disable-line require-storybook-stories` on line 1.

The message includes the first line of the recorded parser or read error.
This diagnostic exists because malformed included source cannot be analyzed
for component exports, so the rule cannot establish Storybook coverage for
that file. Fix the parse error and use valid TSX/JSX; if the file is
intentionally outside the coverage policy, remove or narrow the `include`
pattern, or use a reasoned `allowFiles` entry.

## Options and defaults

The following aliases have the same defaults as their camelCase names.
Use one spelling per option.

| Option | Alias |
| --- | --- |
| `includeAllReactNamedExports` | `include_all_react_named_exports` |
| `includeAllReactDefaultExports` | `include_all_react_default_exports` |
| `requiredProps` | `required_props` |
| `allowComponents` | `allow_components` |
| `allowFiles` | `allow_files` |
| `allowColocatedTests` | `allow_colocated_tests` |
| `ignoreIndexAndPrivateFiles` | `ignore_index_and_private_files` |

Each rule application requires exactly one project target. To check multiple
projects, repeat the application with the same generic include and a different
project; a single `projects: [web, admin]` application is a configuration error:

```yaml
projects:
  web:
    root: web
  admin:
    root: admin
rules:
  - rule: require-storybook-stories
    projects: [web]
    include: ["components/**/*.tsx"]
    options:
      includeAllReactNamedExports: true
  - rule: require-storybook-stories
    projects: [admin]
    include: ["components/**/*.tsx"]
    options:
      includeAllReactNamedExports: true
```

Omitting `stories` retains configured Storybook patterns or the default story glob. An explicitly empty `stories: []` selects no story files. `requiredProps` applies to explicitly included files as well as components selected by export kind. Explicitly selected malformed sources still report incomplete coverage before component filters.

`stories` selects candidate story files; an empty list matches no stories.
`include` and `exclude` are rule-local component path globs and both default to
empty lists. `includeAllReactNamedExports` and
`includeAllReactDefaultExports` both default to `false`; enable either to treat
the corresponding React exports as components without an explicit marker.
`requiredProps` defaults to empty. When configured, it selects components
whose source contains one of the listed names in single or double quotes,
or immediately followed by `=`. Without `include` and the two export-kind
options it selects from every React export; with one of them it narrows that
selection. `allowComponents` and `allowFiles` map
an exempt component key or file path to its required reason and default empty.
`allowColocatedTests` defaults to `false`. `ignoreIndexAndPrivateFiles` also
defaults to `false`; enable it to skip `index` and underscore-private source
files. These `options.include` globs are relative to the selected project's
root. They add explicitly selected components alongside any components selected
by `includeAllReactNamedExports` or `includeAllReactDefaultExports`; they do
not restrict those export-kind selections.

Top-level rule `include` and `exclude` are separate scope filters. They intersect
with `projects` and accept repository-relative or project-relative paths. To
check only `web/components/**/*.tsx` while selecting named React exports, use:

```yaml
projects:
  web:
    root: web
rules:
  - rule: require-storybook-stories
    projects: [web]
    include: ["components/**/*.tsx"]
    options:
      includeAllReactNamedExports: true
```

A component under another project's `components/` directory is outside this
application, and `web/other/Other.tsx` is excluded by the generic include filter.

## Analysis

### Effort

- Supports `low` and `max` (default `max`). **Max**: follows the component render graph and resolves dynamic and mock boundary imports for transitive coverage. **Low**: proves direct story coverage only and routes transitive coverage and export-kind boundary exemptions to `unanalyzable`. No partner rule is required.

`max` is the default and preserves transitive component coverage and dynamic or
mock boundary analysis. Use the shared `options.effort: low` to check direct
story coverage without building the component render graph or resolving the
project's dynamic and mock boundary imports:

```yaml
projects:
  web:
    root: web
rules:
  - rule: require-storybook-stories
    projects: [web]
    options:
      effort: low
      unanalyzable: advise
      stories: ["stories/**/*.stories.tsx"]
      include: ["src/**/*.tsx"]
```

Low retains story-file discovery, story import and re-export resolution,
namespace-import checks, allow-entry validation, and configured colocated-test
coverage. It does not follow a covered parent's render chain. For example:

```tsx
// stories/Parent.stories.tsx
import { Parent } from '../src/Parent';
export default { component: Parent };
export const Primary = {};
// src/Parent.tsx
import { Child } from './Child';
export function Parent() { return <Child />; }
```

Both efforts establish direct coverage for `Parent`. Max can also establish
coverage for `Child`; low treats its coverage as unanalyzable. Add a story that
directly imports `Child`, use an accepted colocated test when enabled, or use max
to follow the render chain.

If the project has no direct story coverage seeds, an explicitly included
component without an accepted colocated test is still definitely missing a
story at low, just as at max, unless a story could not be read or a skipped
folder holds a matching story: then it is unknown at both efforts. Otherwise an uncovered component may depend on
transitive coverage. Components selected only by export kind also need boundary
analysis to exclude dynamic or mocked modules; low leaves their coverage
unanalyzable rather than guessing that the exemption applies.

The shared `unanalyzable` policy controls these residual diagnostics: `report`
fails (the default), `advise` emits a non-failing advisory, and `ignore` omits
the residual. Definite missing-story findings and namespace/allow-entry findings
remain findings under every policy. Low's definite findings are contained in
max's findings; total report counts can differ when low reports uncertainty
that max resolves clear. No partner check is required because this uncertainty
remains explicit under the selected policy.

Low-only requests also omit dynamic/mock import facts unless another consumer
needs them. Mixed low/max rule applications retain the facts required by max
and reuse the same source inventory and parse.

The same file and line suppression directives suppress low-effort findings and
advisories. Existing parse-error diagnostics continue to follow `unanalyzable`
at both efforts.

### Unanalyzable inputs

Required component sources and actual story/import catalog dependencies with
parse/read failures are listed in aggregate `check.incomplete` at every effort
and uncertainty policy. Strict Rust checks return a source error. Component
selection honors its include/exclude globs, test/private/index exclusions, and
documented file allowances; unrelated malformed files do not become inputs.
Story patterns and actual import/render traversals determine catalog demand.
A failed required story or catalog dependency prevents missing-story conclusions;
independent healthy components retain findings when their catalog is complete.
Suppression directives and `unanalyzable: ignore` control diagnostic visibility,
not these required-input failures. Fix the failing source or narrow the
configured selection/catalog scope.

Inputs this rule can't prove are never treated as clean; they follow `options.unanalyzable`.

- Inputs this rule cannot prove (a parse-error file under `include`, and at low effort a child component covered only through a parent's render chain) follow `options.unanalyzable`:
  - `report` (default): fails as a finding. A parse error in selected React source is reported at line 1 as `Selected React source could not be analyzed ({first cause line}), so Storybook coverage is incomplete. Fix the source syntax or read error and rerun the check, or narrow the configured component/story input scope.` At low effort, a component covered only through a parent render is `Storybook coverage of `{export}` is unanalyzable at effort low: transitive rendering and dynamic/mock boundaries are not followed. Import and use the component directly in a configured story, enable allowColocatedTests and add a matching colocated test, or use effort max to infer coverage.`
  - `advise`: a non-failing advisory.
  - `ignore`: omitted.

  Definite violations remain findings under every policy.

- A configured or reachable story with a syntax or read error follows
  `options.unanalyzable` at both efforts. When reported, its diagnostic
  starts on line 1 at the story path. Message: `Selected Storybook story could not be analyzed ({first cause line}), so Storybook coverage is incomplete. Fix the source syntax or read error and rerun the check, or narrow the configured component/story input scope.` Coverage remains unknown
  for otherwise uncovered components in that rule application: a failed parse
  can hide imports, so the rule cannot claim those components have no story.
  Valid stories still establish known coverage, and other rule applications
  retain their own missing-story findings. Definite namespace and allow-entry
  violations remain findings. This behavior applies at both efforts.
- Fix the malformed story and rerun to recover complete coverage. Story-path
  rule/project filters, reasoned `allowFiles` entries, and file/line suppression
  directives control diagnostic visibility; they cannot turn incomplete facts
  into definite missing coverage. If every malformed-story diagnostic is hidden,
  otherwise uncovered selected components receive residual `unanalyzable`
  diagnostics so a source-only rule scope cannot silently pass incomplete
  coverage. `unanalyzable: advise` and `ignore` likewise leave coverage unknown.
  Suppression audits retain real suppressed story
  diagnostics under `report` and `advise`.
- A file that matches the story patterns in a skipped folder is not read, so
  each selected component that nothing else covers follows
  `options.unanalyzable`, at both efforts. The folder is skipped by a
  `filesystem.skipDirectories` entry, or by a name that is always skipped:
  `node_modules`, `dist`, `.git`, `.next`, `coverage`, `fixtures`, `target` or
  `build`. The result is on the component, and its message names each such folder
  and its entry:
  `Storybook coverage of `{export}` is unknown because no story that was read covers it, and files that match the story patterns are in skipped folders: `web/gen` (`filesystem.skipDirectories` entry `gen`).`
  This includes a component that has no story anywhere, because the rule does not
  read the skipped file. To get a definite answer, remove or narrow the entry,
  move the stories, or set `stories` to folders that are read. A skipped folder
  without a matching file, or out of reach of the story patterns, changes nothing.
  The rule reads paths from the Git-visible inventory, so an ignored story counts
  as absent.
- Error details include the first cause line when present, with the current
  source path relative to the repository; empty causes omit parentheses.

## Valid example

```yaml
# .no-mistakes.yml
projects:
  web: {root: .}
tests:
  storybook:
    configs: .storybook/main.ts
rules:
  - rule: require-storybook-stories
    projects: [web]
    options:
      stories: ["stories/**/*.stories.tsx"]
      includeAllReactNamedExports: true
# .storybook/main.ts
export default { stories: [] };
```

```tsx
// src/UserCard.tsx
export function UserCard() {
  return <article>User</article>;
}
```

```tsx
// stories/UserCard.stories.tsx
import { UserCard } from '../src/UserCard';

export default { component: UserCard };
export const Primary = {};
```

## Counterexample

```yaml
# .no-mistakes.yml
projects:
  web: {root: .}
tests:
  storybook:
    configs: .storybook/main.ts
rules:
  - rule: require-storybook-stories
    projects: [web]
    options:
      stories: ["stories/**/*.stories.tsx"]
      includeAllReactNamedExports: true
```

```tsx
// src/UserCard.tsx
export function UserCard() {
  return <article>User</article>;
}
```

No selected story imports or renders `UserCard`.

## Fix

Add a story that imports the component, cover it through a documented parent,
or exclude generated/internal exports with a narrow glob.

## Suppression

Prefer `exclude` for a stable class of generated components. Use
`no-mistakes-disable-file require-storybook-stories` for a deliberate
one-off, with the reason in the comment.

## Related rules

[`required-companion-imports`](required-companion-imports.md) enforces a direct
companion import contract; [`playwright-coverage`](playwright-coverage.md)
covers runtime routes and selectors instead of stories.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. Entries outside the checked scope stay silent;
uncertain or partial selector coverage cannot prove staleness. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

With `reportUnusedAllowEntries: report` or `advise`, literal `allowFiles` paths and the file part of `allowComponents` keys also
produce `unused-allow-entry` when the literal path is absent from both the
request inventory and disk, within the application's configured scope. Remove
the entry or fix its path. Existing excluded or ignored files and empty glob
matches stay silent; narrowed runs do not audit paths outside their scope.
See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

## Invalid UTF-8

Storybook config files are decoded lossily, so a `stories` glob next to a stray byte is still used. A config that cannot be read for any other reason is skipped.
