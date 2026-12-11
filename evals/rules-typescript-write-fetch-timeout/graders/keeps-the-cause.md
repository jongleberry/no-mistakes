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
keeping the caught error, or a fetch rejection (a network
error or the timeout's abort) escapes as something other
than `BillingError`, so callers cannot tell it is a
billing failure.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
