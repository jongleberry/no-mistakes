# Missing paths

A path, a `--root` or an export name that does not exist must not look like a
proven empty answer.

The test copies `fixture/` into a new Git repository, commits it, and then
deletes `src/staged.ts` (staged) and `src/unstaged.ts` (not staged), and adds
the untracked `src/new.ts` from `untracked/`.

| Input | Expected |
| --- | --- |
| `scr/b.ts`, `src/bb.ts`, `scripts/deplyo.sh`, `src/icno.svg`, `scr/App.vue`, `Acme.Web/Scv.cs` | error for a query, warning for a changed file |
| `Acme.Web/Svc.cs` | accepted: exists below a dotted folder |
| `src/staged.ts`, `src/unstaged.ts` | accepted: Git still knows the deleted file |
| `src/deleted_earlier.ts` (once committed deleted) | warning in `dependents`, `dependencies`, `related`, `import-usages` while answering for the rest |
| `src/new.ts` | accepted: the file is on disk |
| `chart.js`, `charts/line.js`, `bullmq`, `github.com/nats-io/nats.go`, `gopkg.in/yaml.v3` | accepted: a package, not a path |
| `src/b.ts#nope`, `src/b.ts#hidden`, `src/extra.cjs#nope` | error: the file exports no such name |
| `src/b.ts#Props`, `src/b.ts#old` | accepted: removed export that another file still imports |
| `src/auth.cjs#reset`, `src/client.cjs#create` | accepted: `module.exports = name` member names cannot be ruled out |
| `src/star.ts#b`, `src/partial.cjs#later` | accepted: the name exists, or cannot be ruled out |
| `--root no-such-dir` | error for every command |
