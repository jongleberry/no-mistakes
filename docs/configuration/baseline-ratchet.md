# Check baseline ratchet

A baseline separates existing debt from new findings. New or stale entries fail
the gate so that a previously fixed problem cannot silently return under an old
allowance.

An allowance covers one problem, not one place. Changing the SQL behind a call,
or swapping one unregistered dependency for another, is a new finding even when
the call or the reported line stays the same.

For named functions, a complexity advisory follows the qualified function name
within its file. Adding parentheses around an arrow parameter leaves the
allowance in place. Replacing the function with a differently named one leaves
a stale allowance and reports the new function.

Across files the same qualified name can mean a move, a copy or a replacement.
A unique match is a suggestion for human review. Confirming it spends one
stale allowance on one new site and leaves other debt unchanged. A copy with
its original still covered has no spare allowance. Multiple candidates remain
new until the ambiguity is resolved.

An unresolved member query can still account for an existing allowance.
When an imported builder hides the SQL or a spread can overwrite the final
query text, the report explains the uncertainty. Refresh keeps unmatched
member-query allowances in that file until the scan can distinguish them.

JSON Lines storage keeps each entry together during merges. Competing
changes to a count and its analysis scope surface as a conflict.

An old SQL advisory can point to a builder after its callers have been fixed.
Appending text to a parameter alone does not mean the helper executes SQL.
The check preserves allowances when an excluded caller or a local rule can
still account for the advisory. For example, explicit column checks can report
on an unexecuted append.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/baseline-ratchet.md)
