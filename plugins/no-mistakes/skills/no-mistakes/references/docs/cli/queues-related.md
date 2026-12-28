# `no-mistakes queues related`

Print queue files and virtual job nodes related to inputs.

For an imported worker, inspect the selected export's first parameter in
the defining file, including through barrels. A function literal before
`||` or `??` makes the right processor unreachable.

```sh
no-mistakes queues related src/jobs/enqueue.mts --direction both --format paths
```

Use this to connect producers, queue definitions, processors, and workers. A
worker receives queue-wide job edges when the processor accepts all names or
processes other names through a fallback. If dispatch is uncertain, the
CLI warns and only proven dispatch edges remain. An input is a file or a node such as
`src/jobs/enqueue.mts#welcome`. A file may be root-relative, start with `./` or
`../`, or be absolute. A file that does not exist (and is not a known queue
node or deleted file known to Git) is an error with exit code 2. See
[paths that do not exist](README.md#paths-that-do-not-exist).

Key option: `--direction deps|dependents|both`.

Node API: `queueRelated(options)`.

An edge needs its producer file in `projects.<name>.queues.enqueues` and its
worker file in `workers`, when those keys are set. See
[File scope](../configuration/queues.md#file-scope).
A glob that matches no file gives a warning on stderr with its file and line. The
Node API returns only the rows: read `empty-glob` in the `check` list of
`queues()`.

Include the processor source in the analyzed project. Use the module's own
`__dirname` in `` `${__dirname}/vat.js` `` or `path.join(__dirname, "vat.js")`
with a default import from `node:path` or `path`. Either expression can be
assigned to a local `const`. Check stderr for unsupported arguments such as
factory calls, unresolved modules, and uncertain dispatch. A warning can
accompany a partial result when only literal job names could be linked.

For queue-wide links use a file path or default import and a default
function that reads `job.data` or `job.id` directly. Destructuring or
forwarding the whole job can hide a name filter. Use `processors.default`
to select the default function through a namespace import. A named export of
the same function also works. Named imports cannot inherit links from an
unrelated default export.
