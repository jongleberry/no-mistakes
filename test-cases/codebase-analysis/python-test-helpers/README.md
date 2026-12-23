# python-test-helpers

`**/tests/**/*.py` matches helpers as well as tests. A changed helper selects
the tests that use it and is never planned as a test itself.

- `tests/conftest.py`, `tests/api/conftest.py`: fixtures and a nested override.
- `tests/factories.py`: imported absolutely and relatively.
- `tests/hooks/conftest.py`: only an automatic fixture, so nothing is traced and
  the package falls back.
- `shop/tests/seeds.py`: a helper that nothing imports.
- `tests/cases.py`, `tests/scenarios.py`, `tests/exported.py`,
  `tests/generated.py`: they hold or re-export tests, so they stay tests.
- `tests/broken.py`: cannot be parsed, so it stays a test.
- `scoped.yml` excludes `tests/api`.
- `tests/data.py`: test-like names that only hold data, so it is a helper.
- `tests/forms/`: one file per statement form that can define a test.
- `custom/fixture`: pytest is configured with its own test names, so no file is
  proven to hold no tests.
