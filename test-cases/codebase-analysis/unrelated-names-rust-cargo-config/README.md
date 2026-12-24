# Unrelated names (Rust, Cargo config override)

`.cargo/config.toml` overrides a source, so a dependency of `app` can come from
another folder. Names still reach every crate, `lookalike` included.
