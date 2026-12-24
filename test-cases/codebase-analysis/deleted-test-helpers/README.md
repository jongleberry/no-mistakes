# Deleted test helpers

One package per language still uses a helper that a diff deletes. `billing` is
another package of the same language. Except in Rails, its test uses the helper too,
and nothing in the plan can prove that.

- A plan without an environment runs the tests of `shop` and lists the helper in
  `unaccounted_changed_files`.
- `--environment ci` turns `unaccountedChangedFilesFallback` on, so the test in
  `billing` runs too, whatever the limit.
- `one-package.yml` has both folders in one package. The fallback then reaches every
  test, so nothing is listed unless a limit leaves one out.

The diffs:

- `diffs/<language>.diff` deletes the helper that the test in `shop` uses.
- `diffs/elixir-helper.diff` deletes `test_helper.exs`, which every ExUnit run loads.
- `diffs/<language>-test.diff` deletes one file for each name that is a test.
- `diffs/outside.diff` deletes a helper of each language outside every package.

Rails needs no special rule. It is here to keep it that way.
