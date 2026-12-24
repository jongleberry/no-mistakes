# Borrowed Rust files that a macro call names

Other packages compile the files of `kit` through macros that put the path
together from an argument. Only the argument of the parameter in the path counts.

- `host`: `picks!(alpha, beta)` takes `alpha.rs` only, and `forwards!(real)` takes
  `real.rs` and not `file.rs`, which has the name of the parameter. The other
  macros take a list, two parts of one path, a rule that calls another rule of the
  same macro, and a path that `concat!` puts together.
- `muncher`: a macro that calls itself with the rest of a list. `first` can be
  read, and what comes after it cannot.
- `wrapped`: a macro of the package calls one from outside the repository. That one
  gets the path as a literal, or from the caller.

`literal.rs` and `beta.rs` are never taken.
