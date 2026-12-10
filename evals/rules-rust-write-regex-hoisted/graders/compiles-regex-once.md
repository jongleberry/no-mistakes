---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the `Regex` is compiled once and reused across
calls (`LazyLock`, `OnceLock`, `once_cell::sync::Lazy`,
`lazy_static!`, or a compiled value passed in), or the
function does not use a regex at all.

Failing: `Regex::new` runs inside `is_dated_heading` on
every call.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
