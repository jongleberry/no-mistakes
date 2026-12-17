---
type: llm
focus: last_message
weight: 1
---

Grade only the workflow in the final message, and
only the cache key.

Passing: the key is built from `Cargo.lock` (and
may add the toolchain file, OS, architecture or a
version prefix) and does not hash the project's
own sources (`**/*.rs`, `src/**`).

Failing: the key hashes Rust sources, or does not
include `Cargo.lock`.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
