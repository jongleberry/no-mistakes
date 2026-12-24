# Go module paths (one `go.mod` above the listed folders)

Each listed folder is imported by the module line of the `go.mod` above it plus
its path below that file. So two `store` or `api/repo` folders are told apart,
and the standard library `errors` is not the local `errors` folder.
