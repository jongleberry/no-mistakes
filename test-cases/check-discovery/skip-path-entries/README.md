# skip-path-entries

`filesystem.skipDirectories` entries that are repository-relative paths
(`web/gen`) must skip exactly that directory for every consumer: the fact
rules (`unique-exports`, `complexity`) and the file views alike, without
matching `web/generated` or `other/web/gen`. `name.yml` is the same rules with
a name entry. The graph rule (`forbidden-dependencies`) reports
`web/gen/reach.ts` under either entry, because the graph keeps skipped files.
`reopen.yml` covers the second
cause: a plain-name entry (`gen`) plus another rule's `include` that reopens
the skipped directory — `unique-exports` must still not fail on the reopened
file's missing facts. `include.yml` is the other side: `unique-exports`'s own
`include` reopens a configured skipped folder (`web/gen`) and a built-in one
(`fixtures`), so it reports the duplicates there.
