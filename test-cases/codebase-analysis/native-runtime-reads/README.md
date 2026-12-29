# Native test inputs

A Go test reads one input under testdata. Another test in the package
uses no literal path. A change to package test data still runs both.
Python tests read files directly and through an imported module.
The unrelated files check that dynamic paths and lookalike calls do
not create graph edges.

JUnit and PHPUnit read saved numbers. When the plan cannot identify a reader,
it warns about the changed input so the caller can run the suite.
