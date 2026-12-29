# `no-mistakes tests audit`

A comparison between a targeted plan and full-suite execution observations
reveals discrepancies in test selection.

A saved full-suite recommendation omits the test details needed to compare
individual selections with observed executions. The command rejects it with the
original reason and asks for a plan generated with `--full-suite-threshold off --report-size-limit off`.

The plan and observations must identify the same checkout, source snapshot
and full-suite scope. The audit compares the identities supplied by the
producer. It cannot verify them against the checkout.

Observations must preserve which test file executed each source file.
Merged Istanbul coverage loses that link. Zero observed misses means the
available traces revealed no omissions. Incomplete instrumentation or
unexecuted paths can still hide affected tests.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-audit.md)
