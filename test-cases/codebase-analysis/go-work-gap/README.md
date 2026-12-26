# A module that `go.work` leaves out

The root `go.work` lists `app` and not `unused`. Go refuses to test a package of
`unused` while that file is in use, so a plan that selects its test has a warning.
