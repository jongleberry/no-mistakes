# Directory link audit

The planner test creates `alias -> real` beside each project and compares a
mode-120000 link diff with a change to the file under `real`. The Cargo
`include_dir!` and Python package data projects live in `../retarget/audit`.
The skipped-target diff lives in `../audit/skip` and uses `a -> real`.

Go 1.26.8 rejects a directory link in an embed pattern. In a copy of
`../retarget/audit/embed`, with `alias -> real`, running `go test -p 4 ./...`
gave the following output before the tests could run.

```text
# example.com/demo
embed_test.go:3:12: pattern alias/*.txt: cannot embed file alias/price.txt: in non-directory alias
FAIL	example.com/demo [setup failed]
FAIL
```

The Go case therefore has no test selection expectation.
