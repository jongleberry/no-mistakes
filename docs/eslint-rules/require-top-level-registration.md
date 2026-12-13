# require-top-level-registration

## Why

Owner modules must install lifecycle callbacks when imported. A registration hidden behind a condition or deferred function leaves cleanup dependent on runtime control flow. This opt-in rule is excluded from presets. Scope it to owner modules with ESLint `files` or Oxlint overrides.

## Disallowed

```ts
import { register } from "@app/lifecycle";
if (enabled) register(onStop);
```

## Allowed

```ts
import { register as attach } from "@app/lifecycle";
attach(onStop);
```

## Related rules

- [no-consecutive-unbatched-reads](no-consecutive-unbatched-reads.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/require-top-level-registration.md)
