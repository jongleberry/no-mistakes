# A Rust file that cannot be read

`odd/src/binary.rs` is not UTF-8, so it is not known which files it compiles. A
plan for `kit/src/part.rs` then selects the tests of `odd`. `other` can be read
and compiles no file of `kit`, so its tests are not selected.
