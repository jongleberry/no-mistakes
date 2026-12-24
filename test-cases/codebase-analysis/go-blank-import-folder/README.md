# Go blank import of a folder without `go.mod`

`app` imports `store` only for its side effects. `store` has no `go.mod`, so the
end of the import path finds it, and its tests of `app` are selected. `audit` is
not imported. `named` has a `go.mod`, so an import that only ends like its path
does not reach it.
