# Unrelated names (Rust, `include!` without a literal)

The argument of the `include!` cannot be judged at all, so any file may be the
one it takes: names match across packages everywhere.
