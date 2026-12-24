# Filesystem Configuration

`filesystem.skipDirectories` removes directories from discovery. Entries may be
single directory names (such as `dist`), which match at any depth, or
repository-relative directory paths (such as `backend/migrations`). `tests plan`
excludes matching directories from discovery, resource candidates, and graph
construction.

In `check`, only some targets keep a skipped folder:

- An explicit `include` that names the folder reopens it for rules that read
  source files. An `include` of any rule reopens it for `complexity`.
  `unique-exports` is reopened only by its own `include`.
- A `unique-exports` project root inside a skipped folder keeps that project,
  also for other rules.
- The project root of another rule, such as `complexity`, does not keep it. To
  check such a project, add an `include` or remove the entry.
- An `include` does not reopen a skipped folder for `agents-md-max-size`.

A rule that reads source files does not see what a skipped folder holds. For
example, a story there does not cover a component for
`require-storybook-stories`.

```yaml
filesystem:
  skipDirectories:
    - node_modules
    - dist
```

Filesystem rules build one discovery snapshot and reuse its file inventories
across enabled rules. Most rules use the general Git-visible inventory, which
contains tracked files and visible untracked files. Repository-state rules such
as `banned-paths`, and path-existence checks such as `config-path-references`
and `ast-grep-ignore-freshness`, use the snapshot's tracked-only inventory
inside a Git worktree, including tracked files under source skip directories.
Outside Git, they use the
ignore-aware visible inventory as a fallback.
