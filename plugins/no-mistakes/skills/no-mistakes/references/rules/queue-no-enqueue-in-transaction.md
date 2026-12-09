Enable `queue-no-enqueue-in-transaction` in `check` to report independently
durable publishes in inline transaction callbacks or while transaction
handles are live. Declare module exports under `transactions` for callback APIs,
with a zero-based `callbackArgument`, and under `beginTransactions` for
scoped handles. Declare the independently durable APIs under `publishers`. See
the rule.
