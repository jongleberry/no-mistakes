# go-program-tests

An end-to-end test starts a Go program with `go run` or a built binary, so no
import links the two. Each folder is its own module, with an `e2e` test unless
noted.

- `program`: the unit test beside `greeting.go` must not take `e2e` out of the
  plan.
- `untested`: the same program without a unit test.
- `imported`: the program imports `internal/price`, which has a unit test, and
  `internal/stock`, which has none. The program's own test is `package main_test`.
- `outside`: the test of `api` uses `cart`, so a test outside the changed package
  was found.
- `layered`: the program uses `internal/store` through `internal/service`. The test
  of `service` uses only an unexported function, and is still a test outside the
  changed package.
- `library`: two packages that no program uses, and no `e2e`.
- `contract`: `memory` fits an interface that the program declares. Its test does
  not show who runs the program.
- `rooted`: the program is the root of its module. It has its own config, to plan
  with this folder as the root.
- `words` and `runner`: the program in `runner` uses the package of another
  module.
- `shared` and `bare`: the same, but the module of the program has no test.
