# Unrelated names (Rust, computed `include!`)

`app` includes files of `kit`, which does not depend on it. `concat!` of
literals gives a path, so names in `joined.rs` reach `app`. The folder of
`named.rs` comes from a variable, so that file is reported and not linked. A
file in `OUT_DIR` is generated, so `generated.rs` of `kit` is not it, and
`plain.rs` is included by nobody.
