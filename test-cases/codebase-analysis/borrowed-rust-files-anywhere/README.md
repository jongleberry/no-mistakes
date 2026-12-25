# An include that can take any Rust file

Nothing of the path in `odd` and `near` can be read, so each can take any file.
`kit/src/guess.rs` names an item of `host` and one of `near`.

- `close` of `near` has a known use, and `near` can take `guess.rs` too. That is
  one more possible use.
- `shared` of `host` has a known use. `odd` would have to take both `guess.rs` and
  `helper.rs` to add one, which is not reported.
- `lonely` of `host` has no known use, so even that keeps it from being called dead.

`maker` exports a macro with an unreadable path, and `one` and `two` call it. That is
one line of code, so it is reported once.
