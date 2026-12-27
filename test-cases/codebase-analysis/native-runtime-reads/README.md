# Runtime inputs in Go and Python

A Go test reads one input under testdata. Another test in the package
uses no literal path. A change to package test data still runs both.
Python tests read files directly and through an imported module.
The unrelated files check that dynamic paths and lookalike calls do
not create graph edges.
