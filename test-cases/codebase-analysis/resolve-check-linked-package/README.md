# `resolve-check` for a linked local package behind its own alias

`apps/web` installs `packages/ui` with `file:`, so `node_modules/@easel/ui` is a link to it.
The repository declares no workspaces. The alias `@easel/ui/*` and the `"./*"` key in the
`exports` of the package both lead to `packages/ui/src`.

`src/page.ts` imports `button`, which exists, and `deleted`, which does not. The `"./*"` key
matches `deleted` too, and this does not prove that its file is there.
