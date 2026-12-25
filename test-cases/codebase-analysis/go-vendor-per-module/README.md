# Go vendored packages, one copy per module

`billing` and `search` each vendor `example.com/lib`. An import reaches only the
copy in the `vendor/` of its own module, also from inside that `vendor/`.
`gateway` vendors nothing: it gets the listed module `example.com/shared` and the
copy in the repository's own `vendor/`, and no other module's copy. `billing`
also vendors `example.com/shared`, and keeps the link to the listed module.
