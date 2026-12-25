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

Two queues of one file whose processors export jobs of the same names:

- `shared-job-name/`: only the emails queue adds the job, so its producer must
  not reach the SMS processors.
- `shared-job-both-queues/`: both queues add the job, so each job node names its
  queue and a producer reaches only its own. `really-reached.yml` is the twin of
  the passing check: its root does add to the SMS queue.
- `shared-job-imports/`: `renamed.ts` and `default.ts` import one queue under
  another name. `reassigned.ts` and `chosen.ts` import a name that can hold
  either queue, so they must reach both.
- `shared-job-one-worker/`: one file has both workers, whose handlers share a
  logger and a wrapper. Each producer must still reach only its own module.
- `unread-queue-name/`: the name of the emails queue cannot be read, so its
  producer reaches nothing, not the SMS processors beside it. `smsQueue` and the
  wrapped `meteredQueue` still reach them.
- `default-queue/`: the emails queue is created in `export default`, so its
  producer reaches the emails worker, not the SMS worker beside it.

`registry-member/`: `Object.assign(registry.jobs, sms)` adds a module to a member
of the registry that the messages worker uses, so that worker is linked to it.
The emails worker in the same file never uses the registry, so it is not.

```sh
no-mistakes dependencies producer.ts --root fixture --format json
no-mistakes check --root shared-job-both-queues --format json
```
