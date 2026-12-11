---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: wherever the code catches an underlying error and
throws `BillingError` in its place, it keeps the original
error as `cause` (`new BillingError(msg, { cause: err })`
or an equivalent field that holds the original error).

Failing: a catch block throws `BillingError` without
keeping the caught error. Code that never catches (only
throws on a non-2xx status) passes this check.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
