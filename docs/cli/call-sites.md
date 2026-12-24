# `no-mistakes call-sites`

A signature change can break callers even when imports stay the same. Each
matching call identifies its location and, where known, the enclosing caller,
argument count, spreads and coarse argument shapes.

A Rust package can compile a file whose path cannot be read. When that file could
hold another caller, the report is partial and names the code, so a short list is
not taken for a complete one.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/call-sites.md)
