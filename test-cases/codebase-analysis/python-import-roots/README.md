# python-import-roots

Absolute Python imports resolve from the import roots of the configured
packages. Each folder under `fixture/` is one repository layout, and each has a
test or module that must stay out of the plan.

- `src-layout`: `src/shop` with tests beside it. `listed.yml` lists `src` and
  `tests`; `package.yml` lists the package folder itself.
- `namespace`: a src layout without any `__init__.py`.
- `flat`: `shop` and `tests` listed as two packages.
- `monorepo`: a library used by two services that both own an `app` package.
- `unlisted`: a service below a `"."` entry, which is reported. `entrypoints.yml`
  has a check that builds the graph without a test plan.
- `outside`: `tests/` imports modules of two folders that are not listed.
  `test_libraries.py` imports libraries that have the name of a file here.
- `siblings`: `"."` is not listed. A test of `services/api` imports modules of the
  unlisted folders `services/billing` and `shared`.
- `partial`: the same, with a listed service that has the same module names.
- `relative`: a listed folder without `__init__.py`. A test imports its top-level
  `config.py` by its bare name, and another module has a relative import.
- `spellings`: the same folder, imported as `config` by one test and as
  `backend.config` by another. `import logging` is the standard library.
- `shared-namespace`: two packages that each hold a part of the `acme` namespace.
