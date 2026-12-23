# go-package-tests

Files of one Go package use each other without an import, and `go test` compiles
them into one run.

- `cart`: the tests reach `discount.go` through an unexported name only.
  `totals.go` has a local variable with the same name. `gen.go` is a
  `//go:build ignore` generator in `package main`.
- `api`: imports `cart`.
- `cmd/shop`: `package main`, with no importer.
- `price`: its test is in `package price_test`, and `export_test.go` gives it an
  unexported function.
- `coupon`: unrelated, and declares its own `discount`. `helpers_test.go` holds a
  value its test uses.
- `clock`: one declaration of `ticks` and `read` per platform. The two files never
  compile together. `build.yml` selects Linux.
- `scripts`: two standalone programs that each define `run`.
- `forms`: one file per syntax form that can use a package-level name, and
  `not_*.go` files that hold the same word without a proven use.
- `untested`: a package with no tests.
- `correspondence.yml` adds a `test-correspondence` rule, which must not change
  what `dependents` lists.
