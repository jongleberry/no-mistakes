---
section: breaking
---

### A path that does not exist is an error, not an empty result

These calls exited 0, usually with an empty result. They now exit 2, and the
matching Node API calls reject:

- Any command whose `--root` is not a directory, and any Node API call whose
  `root` is not a directory — including `{ root: "" }`, which used the working
  directory before (omit `root` or pass `"."` instead).
- `dependents`, `dependencies`, `related`, `flow` and `import-usages` for a
  file that is neither on disk nor known to Git. A file deleted in an earlier
  Git commit (including one added and deleted on a merged branch) does not stop
  `dependents`, `dependencies`, `related` or `import-usages`: they answer for
  the remaining files and emit a warning (`deleted-entrypoint` diagnostic or
  `warnings`, plus stderr). When Git history is shallow (such as a default
  `--depth=1` CI checkout) or Git cannot read the repository (for example, a
  container job without `safe.directory`), Git cannot tell earlier deletions
  from misspelled paths, so those four commands emit the neutral warning (`not on
  disk and not known to Git: deleted earlier or misspelled`) and answer for the
  remaining files. A path Git never knew stays exit 2 when full Git history is
  available. Outside a Git repository, only the disk can answer, so missing
  paths stay exit 2. `flow` and `import-usages` take only files and reject
  package names. Misspelled paths below dotted folders (such as
  `Acme.Web/Scv.cs`) are rejected, while domain-prefixed Go module paths (such
  as `github.com/nats-io/nats.go` or `gopkg.in/yaml.v3`) stay accepted.
- `dependents`, `dependencies --symbols`, `related` and `flow` for an export that
  the file does not have (unless another file still imports it, or the file
  uses `module.exports = name`).

```console
$ no-mistakes dependents scr/b.ts
error: not a file: scr/b.ts
$ no-mistakes dependents 'src/b.ts#nope'
error: src/b.ts exports no `nope`
$ no-mistakes check --root no-such-dir
error: invalid --root: root directory does not exist: no-such-dir
```

Correct the path or the name. For a function that is not exported (such as
`src/b.ts#helper`), pass `--relationship call` (Node: `relationships: ["call"]`).
A default export (such as `export default function Button()`) is addressed as
`src/b.ts#default`, not by its local name. A file that you deleted stays valid
while the index or `HEAD` has it, and package names stay valid for `dependents`,
`dependencies` and `related`. On a branch that is behind `origin/main`, a
two-dot `git diff --name-only origin/main` list can include files added on
`main` (which `HEAD`'s history does not have, causing exit 2 on a full clone);
pass `--diff-filter=d` to omit both those and deleted files (and to omit
deleted files for `flow`).

`ci impact`, `impacted-checks` and `tests plan` still exit 0 for such a file.
They name it in `warnings`, and on stderr for `--format paths`. If your script
fails on any warning, leave out files that an earlier commit deleted. For
`impacted-checks` and `tests plan` you can also pass the `--base` that still has
the file (which also includes the diff from that revision in the plan), or
ignore warnings of type `unknown-changed-file`.
