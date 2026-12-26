# A `go.work` in a repository without a config file

Go uses the root `go.work` whether or not no-mistakes has a config. It lists
`app` and not `unused`, so only a changed test of `unused` gets a warning.
