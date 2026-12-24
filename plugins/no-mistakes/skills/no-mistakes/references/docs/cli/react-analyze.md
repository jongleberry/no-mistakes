# `no-mistakes react analyze`

Analyze component traits for target globs.

```sh
no-mistakes react analyze 'web/**/*.tsx' --format json
```

Use this to learn whether components render children, call fetch, use context,
or expose other traits tracked by the analyzer. A target is a file or a glob:
root-relative, starting with `./` or `../`, or absolute.

Node API: `reactAnalyze(options)`.
