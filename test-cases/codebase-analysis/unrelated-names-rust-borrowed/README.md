# Unrelated names (Rust, borrowed files)

`app` compiles files that lie in the folder of `kit`, which does not depend on
`app`. Names in those files still reach `app`:

- targets and a build script named in a manifest: of `app`, of `tool` (a
  dependency that is not listed) and of `loner` (which nothing lists);
- an `include!` and a `cfg_attr` path in `app`, and an `include!` in `loner`.

`tool`, `loner` and `kit/fuzz` depend on `app`, so names in a file that they
compile can be the ones of `app`.

A package inside another one is its own package. `kit/fuzz`, which the
workspace excludes, takes files of `kit`, and `app` takes a test of `nested`,
a package in its own folder. `kit/plain` only takes its own file, so names there
stay unlinked.

`kit/tests/own.rs` is compiled by nobody else, so the same names in it do not.
`kit/tests/written.rs` only has a written path, which nothing follows.
