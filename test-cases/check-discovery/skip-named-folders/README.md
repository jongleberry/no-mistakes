# skip-named-folders

A path entry in `filesystem.skipDirectories` (`web/gen`) keeps what a rule names
by a project root or `options.roots`, what `include` names for `complexity` and
`unique-exports` (not for a filesystem rule), and what a cross-file check links.

| Config | What names or links `web/gen` | Expected |
| --- | --- | --- |
| `owned.yml` | A project root, and `options.roots` | The rules report there |
| `include.yml` | A filesystem rule's `include` | Nothing: that rule needs a project root |
| `braces.yml` | A brace `include` on `complexity` | Reported |
| `globstar.yml` | A wildcard `include` on `complexity` | Reported |
| `unique.yml` | A brace `include` on `unique-exports` | Reported |
| `queues.yml` | A producer there, its worker in `src` | No unmatched finding |
