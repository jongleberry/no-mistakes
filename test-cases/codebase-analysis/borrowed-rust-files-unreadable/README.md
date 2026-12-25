# A Rust file that cannot be read

`odd/src/binary.rs` is not UTF-8, so it is not known which files it compiles. A
plan for `kit/src/part.rs` then selects the tests of `odd`. `other` can be read
and compiles no file of `kit`, so its tests are not selected.

The file is saved as `binary.rs.fixture`, and the tests rename it in a copy.
CodeQL reads each module of a Cargo package, and it panics when one of them is
not UTF-8. Then none of the Rust code in this repository is scanned.
