# Borrowed Rust files that cannot be read, and a glob re-export

The crate root of each package has `pub use helper::*`, and the package compiles a
file of `kit` that cannot be told. The file takes an item from the crate root, so
its path does not name `helper`.

- `folder`: the folder of `part.rs` comes from an environment variable. `part.rs`
  also uses names without a `use` that names them, and has a module `inner`.
- `filled`: the same in the body of a macro, with an argument in the path.
- `outside`: a macro from outside the repository gets the path.
- `quoted`: `quote!` writes the `include!`.
- `torn`: the text is not even Rust tokens, and it names `by_torn.rs`.

Those items are uncertain. No include can take `alone.rs`, so `UnusedItem` stays
unused.
