# Unrelated names (Rust, computed `include!`)

`app` includes files of `kit`, which does not depend on it. `concat!` of
literals gives a path, and a part that cannot be judged before a file name
borrows every file of that name, so names in `joined.rs` and `named.rs` reach
`app`. A file in `OUT_DIR` is generated, so `generated.rs` of `kit` is not it,
and `plain.rs` is included by nobody: their names do not.
