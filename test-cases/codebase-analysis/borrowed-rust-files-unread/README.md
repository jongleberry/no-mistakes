# Borrowed Rust files that cannot be read

Each package compiles a file, but which one cannot be told:

- `host`: the folder of `part.rs` comes from an environment variable, so the
  file can be any `part.rs`;
- `embed`: a macro from outside the repository gets the path of a file;
- `writer`: `quote!` writes the `include!`, so another package compiles it;
- `torn`: the text is not even Rust tokens, and it names `by_torn.rs`.

`crate::helper` in those files can then be the one of the package. That is
reported and never a link. `kit/src/alone.rs` is none of these files, so `note`
of `host` stays unused.

`join` of `host` has a caller that can be read, `tests/flow.rs`, and one that
cannot, `part.rs`. `relay.rs` calls `base`, and `part.rs` calls `relay.rs`, so what
runs `base` is only partly known.

It also works the other way. `host` calls `decl` of `part.rs` by its bare
name, and `above` calls `host::raise`. The path also fits `known/part.rs`: `host`
calls its `called`, which has a known user in `kit` too.
Nothing names `spare`, so that one is unused.
