# Borrowed Rust files

`kit` depends on nothing. Other packages compile its files. Each file but
`both.rs` calls `crate::helper::assist()`, which is then the `helper` of the
package that compiles it. `other` has a `helper` too, but compiles no file of `kit`.

- `host` takes files through macros: `include!` and `#[path]` in the body of a
  `macro_rules!`, a path or a name that the call passes on, a path below
  `CARGO_MANIFEST_DIR`, and code in the arguments of `cfg_if!`.
- `dock` takes files through attributes: a `cfg_attr` that moves the folder of an
  inline module, a `cfg_attr` that is always on, and a module in a function.
- `loner`, which is not listed, and `torn` have a syntax error after their
  `include!`.

`kit` and `dock` both compile `kit/src/both.rs`. Nobody takes `kit/src/alone.rs`.
