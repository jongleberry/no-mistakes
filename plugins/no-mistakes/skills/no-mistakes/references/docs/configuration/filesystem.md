# Filesystem Configuration

`filesystem.skipDirectories` removes directories from discovery unless a rule
target root intentionally preserves them. Entries may be single directory names
(such as `dist`) or repository-relative directory paths (such as
`backend/migrations`). A name entry matches a directory of that name at any
depth; a path entry is anchored at the repository root and matches exactly that
directory tree, so `web/gen` skips `web/gen` but neither `web/generated` nor
`other/web/gen`. Every check reads the same skipped inventory: filesystem
rules, fact-based rules such as `unique-exports`, and `complexity` all leave
the directory out. To check a skipped folder with one rule, name it in that
rule's `include` (such as `web/gen/**`); the file stays out of rules whose own
`include` does not name it. Write the folder out in that `include`, or name it
after a leading `**/`, as in `**/gen/**`: with a brace or wildcard before the folder, such as
`{src,web/gen}/**`, `*/gen/**` or `web/*/gen/**`, the folder stays skipped and
nothing says so. Graph rules such as `forbidden-dependencies` still
follow imports into a skipped folder and can report a file there, for a name
entry and a path entry alike. `tests plan` excludes matching directories from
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
