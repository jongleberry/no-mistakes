# Queue workers with several processors modules

Each worker is linked to the processors module that its own handler uses.

`fixture/`:

- `worker.ts`: two queues of one `queues.ts`, each handled from its own
  processors module in one file.
- `declared.ts`: a handler and a registry declared in the file, for queues with
  one definition file each. Both modules export `build`, and each worker must
  reach only its own.
- `imported.ts`: the handler is imported, so it does not show which module it
  uses and the worker is linked to both.

`shared-job-name/` shows a limit: a job is known by its definition file and
name, so two queues of one file that both handle `cleanup` share one job.

```sh
no-mistakes dependencies producer.ts --root fixture --format json
no-mistakes check --root shared-job-name --format json
```
