---
section: breaking
---

### `resolve-check` passes an import of a git-ignored file

An import of a file that Git ignores, such as a generated module, was
`unresolved`. It now has the new status `ignored` and an `ignoredBy` object with
the file and the ignore rule. It does not fail the check, so the command can exit
0 where it exited 1, and `resolveCheck()` and the `resolveCheckDependencies`
report can return `allResolve: true`.

Who is affected, and what to do:

- A caller that reads `status`: handle `ignored`. The row has no `resolved`
  value and its specifier is not under `unresolved`.
- A caller that relied on the failure, for example to notice that generated files
  are missing: fail on rows whose `status` is `ignored`.

Two real mistakes can now pass, and their rows are `ignored`. A build output that
is left on disk after its source was removed or renamed passes on that machine;
a fresh checkout still fails. A value import of a module that only has a
declaration, such as `x.d.ts`, passes when an ignore rule covers the missing
`x.js`, because that looks the same as a checkout that has not built yet.

A type import of `./x.mts`, `./x.cts`, `./x.ts`, `./x.tsx` or `./x.jsx` now resolves to
`x.d.mts`, `x.d.cts` or `x.d.ts` when nothing else matches, as in TypeScript. The
graph gains these `type-import` edges, so `dependents` and `tests plan` can return
more files, and [`forbidden-dependencies`](../rules/forbidden-dependencies.md) can
report a path through one.
