# Filesystem Configuration

`filesystem.skipDirectories` removes directories from discovery unless a rule
target root intentionally preserves them. Entries may be single directory names
(such as `dist`) or repository-relative directory paths (such as
`backend/migrations`). A name entry matches a directory of that name at any
depth; a path entry is anchored at the repository root and matches exactly that
directory tree, so `web/gen` skips `web/gen` but neither `web/generated` nor
`other/web/gen`.

In `check`, filesystem rules, `complexity` and `unique-exports` leave a listed
folder out. To check it with one of them:

- A filesystem rule such as `no-empty-or-comments-only-files` or
  `rust-max-lines-per-file`: give it a project root or `options.roots` that
  names the folder. Its `include` alone does not reopen the folder
  (`forbidden-lint-suppressions` is the exception).
- `complexity` and `unique-exports`, path entry: give the rule a project root in
  the folder, or any `include` that matches the files. An `include` decides for
  itself, so a broad one such as `**/*.ts` keeps the folder; add an `exclude` to
  leave it out.
- `complexity` and `unique-exports`, name entry: write the folder out in
  `include`, as in `web/gen/**`, or name it after a leading `**/`, as in
  `**/gen/**`. A brace or wildcard before the folder does not reopen it.
  `complexity` also checks such a folder when another rule's `include` reopens
  it; add an `exclude` to leave it out.

For `complexity` and `unique-exports`, a name with a trailing slash (`gen/`)
means the same as the name (`gen`), except that `complexity` leaves the folder
out even when only another rule's `include` reopens it. Filesystem rules skip
only a top-level `gen` for `gen/`.

`test-no-unmocked-dynamic-imports` does not follow a dependency into a skipped
folder, unless its project root or `include` names the folder.

Checks that link files, such as `queues` and graph rules such as
`forbidden-dependencies`, still read a folder listed by path, so a producer
there still matches its worker. `tests plan` excludes matching directories from
discovery, resource candidates, and graph construction.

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
