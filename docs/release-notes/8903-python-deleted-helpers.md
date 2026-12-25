---
section: test-plans
---

### `tests plan python` covers deleted nested helpers and `@staticmethod` tests

`tests plan python` can now select more tests. A helper or `conftest.py` that a
diff deletes from a nested folder such as `shop/tests/` runs the tests of its
package, as one deleted from the top-level `tests/` already did. A changed
`conftest.py` also selects tests that are static methods and use its fixtures.
The [saved example](../../test-cases/codebase-analysis/python-test-helpers/deleted/fixture)
has one diff per case.
