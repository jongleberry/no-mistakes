# Imported skipped files

Files in `build`, `coverage`, `dist`, `fixtures` and `target` join the graph of
`dependencies`, `dependents` and the reverse queries only when an analyzed file imports them. Tests
copy `fixture` and run `git init` on the copy.

- `src/cli.ts`, `src/build/index.ts`: a folder import into a skipped folder.
- `test/value.test.ts`, `test/fixtures/value.ts`: a skipped importer of the
  target.
- `src/chain.ts`, `src/fixtures/first.ts`, `src/fixtures/second.ts`: a chain.
- `src/fixtures/unimported*.ts`: imported by nothing analyzed, so they stay out
  although they import analyzed code.
- `src/excluded.ts`: imports a file under each `skipDirectories` entry (by name
  and by path) and an ignored file.
- `src/uses-alias.ts`: a `paths` alias with an emitted `.js` suffix.
- `src/uses-subpath.ts`: a `#` import of the root package.
- `src/uses-installed.ts`: a file under `node_modules`, which never joins.
- `packages/lib`: a package import that resolves to `src` with a tracked `dist`
  beside it, while `src/uses-dist.ts` imports that `dist` file directly.
- `packages/built`: a package whose only entry is a tracked `dist` file.

`check.yml` shows that `check` graph rules answer as before.

The clean twin is `../skipped-files`: it has a skipped source that nothing
imports, so imports are probed and nothing is admitted.
