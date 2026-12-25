---
section: checks
---

### `forbidden-dependencies` can report non-UTF-8 files

- [`forbidden-dependencies`](../rules/forbidden-dependencies.md) can newly report an
  import of a PHP, Ruby, Java, Kotlin, Dart or Python file that is not UTF-8,
  because the file now
  [stays in the graph](8768-lossy-language-sources.md#sources-that-are-not-utf-8-stay-in-graphs-and-test-plans).
  Remove the import, or add an entry under `exceptions`.
