# Borrowed Rust files that use the crate root

Other packages compile the files of `kit`. Each file takes an item from the root
of the package that compiles it, as in `use crate::CondItem`, so its path does
not name the module that declares the item.

- `globbed` re-exports with `pub use helper::*`, and `named` with
  `pub use helper::{…}`. Both take a file through a macro body, a path from
  `concat!`, and a `cfg_attr`. `globbed` also takes one in a function, one in an
  inline module that only a macro body holds, and one in its own folder.
- `macroed` re-exports in a macro, and `distant` is not listed. Where their root
  gets the item cannot be told.
- `one` and `two` each define a macro `shared!` that takes a file, and each
  exports one named `offered!`. `user` depends on `one` and calls that one. `one`
  also has a macro that another macro defines, and one that a file of `kit` calls.

On other systems than Unix, the `cond.rs`, `stand_in.rs` and `by_macroed.rs`
beside the declaring file are compiled instead.
