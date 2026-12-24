# Unrelated names (Go)

`app/users/store` and `app/orders/store` share a package name and two function
names. The rest keeps its edges: a package split over files, aliased and dot
imports, `go.work`, and `services/api`, whose `go.mod` is above the configured
folder.
