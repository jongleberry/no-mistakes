---
section: breaking
---

### `tests targets python` has no command for a file without tests

`tests targets python tests/conftest.py --format commands` now exits 2 where it
exited 0. It printed `pytest tests/conftest.py`, which collects nothing. The same
holds for a helper such as `tests/factories.py`. The JSON report has an empty
`tests` list and a warning that names the file. A file with `>>>`
examples keeps its command where the pytest configuration runs them.

Do not pass such a file to `tests targets`. Ask for the tests that use it:

```sh
no-mistakes tests plan python --root . --changed-file tests/conftest.py --format commands
```
