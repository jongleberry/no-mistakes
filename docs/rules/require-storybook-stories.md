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

An export made by a custom wrapper, such as
`export const Account = withSession(AccountView)`, is a component too when the
code of `withSession` shows that it returns one. When the wrapper comes from a
library, the rule cannot know, and says so instead of passing over the export.

Counterexample: exporting `UserCard` without a reachable story importing it or a
parent that renders it.

A story's own import and a rendered child are followed to the file that defines
the component, through a relative import, a tsconfig `paths` alias, a workspace
package, or a barrel file that re-exports it. A component from an installed
library is ignored.

`import()` in a story counts like a static import when the code shows which
name it takes: `const { Badge } = await import('@acme/ui')`,
`(await import('@acme/ui')).Badge`, `import('@acme/ui').then((ui) => <ui.Badge />)`,
`ui.Badge` or `<ui.Badge />` after `const ui = await import('@acme/ui')`, or
React's `lazy` with a callback that returns the `import()`, which takes the
default export. A story that only loads or mocks a package shows none of its
components, so a bare `import('@acme/ui')`, `vi.mock('@acme/ui')`, and a name
that the package does not export cover nothing.

A story that another story loads with `import()`, and takes a name from, is
followed like one in an `import` statement. That includes a `.stories.` or
`.story.` file outside the `stories` globs, and its own findings are then
reported.

## Why and when

Use this rule for component libraries where exported UI is expected to have an
interactive, reviewable Storybook scenario before it is consumed by the app.

## What it catches/requires

Each selected exported component must be reachable from a configured story or
an allowed covered parent. Generated components and intentionally ineligible
exports should be excluded explicitly. Only components in `.tsx` and `.jsx` files
are selected: a component in a `.js` file needs no story.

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

The message includes the first line of the recorded parser or read error.
This diagnostic exists because malformed included source cannot be analyzed
for component exports, so the rule cannot establish Storybook coverage for
that file.

A story in a folder that `filesystem.skipDirectories` skips is not read, so the
rule cannot tell which components it covers. When a skipped folder holds a file
that matches the story patterns, a component without another story is
unanalyzable and not a missing story. The message names the folder and the
entry. The rule looks only at the paths of skipped files. A skipped folder
without such a file changes nothing, so a component without a story is still
reported as missing one.

## Valid example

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

```tsx
// src/UserCard.tsx
export function UserCard() {
  return <article>User</article>;
}
```

No selected story imports or renders `UserCard`.

## Related rules

[`required-companion-imports`](required-companion-imports.md) enforces a direct
companion import contract; [`playwright-coverage`](playwright-coverage.md)
covers runtime routes and selectors instead of stories.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. Entries outside the checked scope stay silent;
uncertain or partial selector coverage cannot prove staleness. See
[allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/require-storybook-stories.md).
