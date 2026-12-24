# Unrelated names (Rust)

`orders` and `mailer` do not depend on each other. Both have a `Store` and a
`widget` module with the same method, and `mailer` has a method named like a
module of `orders`.

`orders` reaches `shared`, `base` (through `shared`), `pricing` (renamed),
`audit` (`workspace = true`), `platform` (a `cfg` target), `testkit` (a
dev-dependency) and `codegen` (a build dependency). Each has a type whose `impl`
is in a second file, so only the method name leads there.

`gateway` reaches `vault` through `bridge`, a member that is not configured.
`loose/` has no `Cargo.toml`, and `gateway/src/broken.rs` does not parse.
`mailer` also compiles a file of `codegen` through `#[path]`, so names still
reach that file.
