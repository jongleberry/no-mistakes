# Deleted test helpers

One package per language still uses a helper that a diff deletes. `billing` is
another package of the same language, so its test must stay out.

- `diffs/<language>.diff` deletes the helper that the test in `shop` uses.
- `diffs/elixir-helper.diff` deletes `test_helper.exs`, which every ExUnit run loads.
- `diffs/<language>-test.diff` deletes one file for each name that is a test.
- `diffs/outside.diff` deletes a helper of each language outside every package.

Rails needs no special rule. It is here to keep it that way.
