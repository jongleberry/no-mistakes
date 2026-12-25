---
section: breaking
---

### `tests why --framework cargo` can exit 2 for a source that cannot be read

When it finds no path and a Rust source, `Cargo.toml` or queue source could not
be read, `tests why --framework cargo` now fails with exit 2 and names the file,
where it answered "no path" with exit 0. `testsWhy()` rejects. The unread file
could hold the missing path. Save the file as UTF-8 or fix its permissions. A
path that was found is still printed, with the file named in `fallback_reason`.

### Sources that are not UTF-8 stay in graphs and test plans

One Latin-1 byte, for example in a comment, removed a PHP, Ruby, Java, Kotlin,
Dart or Python file from `dependencies`, `dependents` and `tests plan`. Only a
Python plan said so. In a file under a queue glob, the same byte made
`queues edges` fail for the whole repository. The file now keeps its edges where
its own compiler or runtime accepts it, so these commands can list more files and
select more tests, and `queues edges` succeeds. The
[saved example](../../test-cases/codebase-analysis/latin1-sources/fixture/php/tests/Latin1Test.php)
is such a test.

A source or manifest that stays unread is named: with kind `unreadable-source`
in `diagnostics`, and with that type in the `warnings` of a plan. Fix its encoding
or permissions, because tests connected through it can be missing. See
[source encodings](../../plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md#source-encodings).
