# python-fixture-users

Which tests a changed `conftest.py`, or a file it imports, reaches.

- `shop`: `tests/conftest.py` imports `src/shop/db.py`. One test takes a fixture
  as a parameter, one relies on an automatic fixture and one has `usefixtures`.
  `unit/` is outside the folder of the `conftest.py`.
- `root`: the same three uses of a root `conftest.py`. `billing` is another
  package, so its test stays out.
- `forms/marks`: every place `usefixtures` can stand, beside tests that name
  other fixtures. The `conftest.py` holds ordinary module code that runs nothing
  of the project.
- `forms/automatic`: an automatic fixture whose dependency a nested
  `conftest.py` overrides. `tests/builders.py` holds no tests, so it gets no
  automatic fixture and its importer stays out.
- `forms/local`: automatic fixtures of a test module and of a class.
- `unknown`: one package per form whose users the analysis cannot list, so the
  package falls back. `clean` is the twin that stays traced. In `django`,
  `namesake`, `chain` and `importedname` no test asks for a fixture, which a
  pytest plugin can use by name.
  In `reexported` and `reexportedplugin` a helper gets `pytest.fixture` from
  another file. `clean/tests/strategies.py` has an ordinary library decorator.
  In `factory` a function of `shared.py` creates the automatic fixture, and in
  `branched` it stands under an `if`. In `hookplugin` the module that
  `pytest_plugins` loads has only a hook, and imports `clock.py`.
- `packages`: `services/api/tests/conftest.py` has a hook and imports
  `libs/core`, so a change there runs both packages. `services/web` stays out.
- `any-*`: a form that can name any fixture, so no `conftest.py` is traced.
- `computed`: a module outside the test paths computes a fixture name. Only a
  change of that module is unknown.
- `broken-plugin`: an ordinary-named pytest plugin outside `tests/` requests a
  `conftest.py` fixture and fails to parse, so the `conftest.py` plan widens
  and graph queries still report the parse warning.
- `renamed`: pytest collects other function names as well.
