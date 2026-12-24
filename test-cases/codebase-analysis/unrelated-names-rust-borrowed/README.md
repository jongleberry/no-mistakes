# Unrelated names (Rust, borrowed files)

`app` compiles files that lie in the folder of `kit`, which does not depend on
`app`. Names in those files still reach `app`:

- targets and a build script named in a manifest: of `app`, of `tool` (a
  dependency that is not listed) and of `loner` (which nothing lists);
- an `include!` and a `cfg_attr` path in `app`, and an `include!` in `loner`.

`kit/tests/own.rs` is compiled by nobody else, so the same names in it do not.
`kit/tests/written.rs` only has a written path, which nothing follows.
