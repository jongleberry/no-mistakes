# Queue workers with several processors modules

Each worker is linked to the processors module that its own handler uses.

- `worker.ts`: two workers with inline handlers. Both processors modules export
  `cleanup`, which only the emails queue enqueues, so it must not reach the SMS
  module.
- `declared.ts`: handlers and a registry declared in the same file.
- `imported.ts`: the handler is imported, so it does not show which module it
  uses and the worker is linked to both.

```sh
no-mistakes dependencies producer.ts --root fixture --format json
```
