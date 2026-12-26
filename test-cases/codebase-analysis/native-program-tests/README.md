# A program with a unit test and an end-to-end test

Each folder is one project for one native test planner, with the same three
parts: a program, a unit test that uses its `greeting` source, and an end-to-end
test that starts the program and imports nothing from it.

When `greeting` changes, the unit test says nothing about the end-to-end test. A
plan that selects only the unit test misses a test that can fail.
`cli_native_program_plans.rs` records which planners keep the end-to-end test.
