# python-test-helpers

`**/tests/**/*.py` matches helpers as well as tests. A changed helper selects
the tests that use it and is never planned as a test itself.

- `tests/conftest.py`, `tests/api/conftest.py`: fixtures and a nested override.
- `tests/factories.py`: imported absolutely and relatively.
- `docs/fastapi.md`: has the name of the library that `tests/factories.py`
  imports `TestClient` from, which does not make it a module of this repository.
- `tests/hooks/conftest.py`: an automatic fixture, for every test below it.
- `shop/tests/seeds.py`: a helper that nothing imports.
- `tests/cases.py`, `tests/scenarios.py`, `tests/exported.py`,
  `tests/generated.py`: they hold or re-export tests, so they stay tests.
- `legacy/tests/broken.py`: cannot be parsed, so it stays a test.
- `scoped.yml` excludes `tests/api`.
- `tests/data.py`: test-like names that only hold data, so it is a helper.
- `tests/forms/`: one file per statement form that can define a test.
- `custom/fixture`: pytest is configured with its own test names, so no file is
  proven to hold no tests. `toml/fixture` has the same in a `pytest.toml`.
- `deleted/fixture`: `diffs/` deletes one file each. `shop/tests/test_cart.py` still
  imports the deleted `factories.py`. `billing` is another package and `tools` is not
  listed. `scoped.yml` leaves out `cases.py`, which exists and holds a test.
- `doctest/fixture`: `shop` runs doctests, so its helper and `conftest.py` with
  examples are tests and `rows.py` is not. `billing` has examples that do not run.
- `mixed/fixture`: Python tests beside Go and Vitest ones. `tests/conftest.py` has
  a hook and calls the Go route, and Vitest runs in full for other `tests/**` files.
  `excluded.yml` leaves every `conftest.py` out of the scope.
