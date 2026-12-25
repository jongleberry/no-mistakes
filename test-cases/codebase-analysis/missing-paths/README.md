# Missing paths

A path, a `--root` or an export name that does not exist must not look like a
proven empty answer.

The test copies `fixture/` into a new Git repository, commits it, and then
deletes `src/staged.ts` (staged) and `src/unstaged.ts` (not staged), and adds
the untracked `src/new.ts` from `untracked/`.

| Input | Expected |
| --- | --- |
| `scr/b.ts`, `src/bb.ts` | error for a query, warning for a changed file |
| `src/staged.ts`, `src/unstaged.ts` | accepted: Git still knows the deleted file |
| `src/new.ts` | accepted: the file is on disk |
| `chart.js`, `charts/line.js`, `bullmq` | accepted: a package, not a path |
| `src/b.ts#nope`, `src/b.ts#hidden` | error: the file exports no such name |
| `src/star.ts#b`, `src/partial.cjs#later` | accepted: the name exists, or cannot be ruled out |
| `--root no-such-dir` | error for every command |
