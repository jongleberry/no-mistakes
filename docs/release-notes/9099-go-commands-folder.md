---
section: breaking
---

### Go test commands run from the root of the repository

`tests plan go`, `tests targets go` and `impacted-checks` printed
`go test ./cart` for a package in the module `shop`. Go answers "go.mod file not
found" to that from the root. The command is now `go -C shop test ./cart`. When
the root `go.work` lists the module, it is `go test ./shop/cart`. Two modules with
the same package path give two commands, where there was one. Commands for a
module at the root stay the same, and so do those for the package at the top of a
module in `go.work`.

When you upgrade:

- Run the commands from the root. A script that first changes to the module's
  folder now fails. This includes scripts that run `base_command` and
  `runner_args` from JSON in the folder of `config`, and callers of
  `testsPlan()`, `testsTargets()` and `impactedChecks()`.
- Don't compare `base_command` with `["go", "test"]`. It can be
  `["go", "-C", "shop", "test"]`.
- Use Go 1.20 or later for a module in a subfolder, or list the module in a root
  `go.work`. Older versions do not know `-C`.
- Add every module to the root `go.work` if there is one. Go refuses the tests of
  a module that it leaves out, as before. `tests plan go` and `impacted-checks`
  now give the warning `go-module-not-in-go-work` for it, and `go-work-unreadable`
  for a `go.work` that is invalid.
