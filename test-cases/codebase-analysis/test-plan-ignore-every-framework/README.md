# Ignoring the changed tests of every framework

One small test suite for each framework that `ignoreChangedTests` accepts.

- `.no-mistakes.yml`: each framework's plan ignores the changed tests of one
  other framework, so every name is read by a plan that did not prepare it. A
  change of that test starts nothing; `shared/prices.json` starts the full suite.
- `configs.yml`: the same for the JavaScript runners that are described by their
  own config files instead of `projects`.
