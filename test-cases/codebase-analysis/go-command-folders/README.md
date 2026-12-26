# Go commands and the folder of the module

`tests plan go --format commands` and `impacted-checks` print commands that run
from the root of the repository. There is no `go.work`, so Go finds a module only
from its own folder.

- `clock`: a package of the module at the root.
- `shop/cart` and `tools/cart`: the same package path in two modules. Each needs
  its own command.
- `libs/words`: a package at the root of its module.
- `extra/size`: `tests.go.modules` leaves its module out.

`go-context` holds modules that a `go.work` covers.
