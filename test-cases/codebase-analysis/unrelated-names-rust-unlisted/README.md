# Unrelated names (Rust, unlisted dependencies)

`orders` depends on `shared`, which is not in `tests.rust.packages`. `shared`
depends on `pricing`, which is, and names reach it. `mailer` is no dependency of
`orders`, although it has a method named like a module of `orders`.

Under `broken/`, one crate depends on a folder without a `Cargo.toml` and one on
a `Cargo.toml` that does not parse, so their names still reach `lookalike`.
