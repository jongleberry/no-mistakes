# Imported skipped files

Files in `build`, `coverage`, `dist`, `fixtures` and `target` join the graph of
`dependencies` and `dependents` only when an analyzed file imports them. Tests
copy `fixture` and run `git init` on the copy.

- `src/cli.ts`, `src/build/index.ts`: a folder import into a skipped folder.
- `test/value.test.ts`, `test/fixtures/value.ts`: a skipped importer of the
  target.
- `src/chain.ts`, `src/fixtures/first.ts`, `src/fixtures/second.ts`: a chain.
- `src/fixtures/unimported*.ts`: imported by nothing analyzed, so they stay out
  although they import analyzed code.
- `src/excluded.ts`: imports a file under each `skipDirectories` entry (by name
  and by path) and an ignored file.
- `packages/lib`: a package import that resolves to `src` with a tracked `dist`
  beside it, while `src/uses-dist.ts` imports that `dist` file directly.
- `packages/built`: a package whose only entry is a tracked `dist` file.

`check.yml` shows that `check` graph rules answer as before.
