# `no-mistakes/vitest-timeout-cap`

## Options

- `defaultMax` sets the maximum config/project `testTimeout` and `hookTimeout`
  in milliseconds and the threshold above which overrides require a reason.
  It defaults to `5000`.
- `overrideMax` sets the maximum timeout for test, suite, hook, and
  `vi.setConfig` overrides. It defaults to `30000`.
  With `requireReason: true`, a reason is still required above `defaultMax`;
  raising this hard cap does not justify an override.
- `requireReason` is `true` by default. Set it to `false` to disable only the
  justification requirement, restoring the cap-only behavior from before #2791.
  Positive values, configuration caps, override caps, and `unknownValues` still
  follow their normal checks. This option must be a boolean.
- `unknownValues` is `"ignore"` by default. Set it to `"finding"` to report
  unresolved timeout expressions. A non-static `require` of `vitest` is an
  unresolved framework binding, so `vt.test(..., timeout)` follows this option
  instead of passing silently. `require(moduleName).test.bind(null)(...)` keeps
  that same advisory.

`const vt = require("vitest")` and `const { test } = require("vitest")` are
test registrations. Reading `cfg.test.testTimeout as number` still sees the
numeric timeout. A pattern or loop write, such as
`[(cfg.test.testTimeout as number)] = [60000]`, `[cfg.test.testTimeout] = [60000]`,
or `for (cfg.test.testTimeout of [60000])`, is not a read of the initializer. `test.apply(null, [name, callback] as const)` still forwards
that callback, including `ctx.onTestFinished`. Repeated loads of the same module are one receiver: `require("vitest").vi.setConfig.call(require("vitest").vi, { testTimeout: 60000 })` and the matching `.apply` still see that timeout. `setConfig` ignores its receiver, so `require("vitest").vi.setConfig.call(require("other").vi, { testTimeout: 60000 })` still sees that timeout.

Both numeric caps must be positive finite numbers. Set the rule in the files
that contain Vitest tests or configuration:

```js
import noMistakes from "eslint-plugin-no-mistakes";

export default [
  {
    files: ["**/*.test.*", "vitest.config.*"],
    plugins: { "no-mistakes": noMistakes },
    rules: {
      "no-mistakes/vitest-timeout-cap": [
        "error",
        {
          defaultMax: 5_000,
          overrideMax: 20_000,
          unknownValues: "finding",
        },
      ],
    },
  },
];
```

- `configRoot` is `false` by default. Enable it only in explicitly selected
  Vitest configuration files to check a plain standalone default-export object.
  An unrelated default export in an ordinary source file is not admitted.

Immutable local API aliases, renamed destructuring, matching bound runtime
receivers, static computed names, `vitest.setConfig`, current suite chains and
returned `extend`/`override`/`scoped` APIs retain SDK provenance. `aroundAll`,
`aroundEach`, global completion hooks and completion hooks on the actual test
context are checked. Table data is not a TestContext. Partially bound or
unresolved framework calls remain findings under finding policy; later call
arguments are never substituted for pre-bound arguments.

Opaque recognized config/test/project/runtime/options carriers and unresolved
relevant spread/merge keys also produce findings under finding policy, including
carriers whose literal timeout field was never observed. Explicit later
overrides recover relevant fields without guessing imported config contents.
These file-local findings do not claim cross-file helper/project closure.

The rule does not discover tests or inspect files outside the configured
globs. Include project configuration files and any Vitest project files that
should be checked.

## Staged rollout

1. Keep the rule enabled as an error, with the existing caps and
   `requireReason: false`. ESLint/Oxlint still rejects invalid and oversized
   timeouts, including under `oxlint --deny-warnings`:

   ```json
   {
     "rules": {
       "no-mistakes/vitest-timeout-cap": ["error", {
         "defaultMax": 5000,
         "overrideMax": 30000,
         "requireReason": false
       }]
     }
   }
   ```

2. Audit a separate lint run with `requireReason: true`. Its `reason` messageId
   identifies missing justifications; use this audit outside the blocking CI
   command while adding specific adjacent comments to existing long overrides.
3. Enable `requireReason: true` in selected file overrides as those files are
   migrated. Finally remove `requireReason: false` (or set it to `true`) from
   the main configuration. The default then enforces reasons everywhere.

Turning the whole rule down to a warning would also weaken cap enforcement;
use the option to keep those checks blocking during the rollout.

## Fix

Use the shortest timeout that covers the work and make asynchronous completion
explicit. Replace arbitrary sleeps with a readiness signal, event, or fixture
barrier. For slow external work, move setup behind a deliberate test seam and
keep the required environment provisioned; do not raise a timeout to mask
missing credentials or a stalled dependency. For a justified individual override,
keep the project default small, choose a value within `overrideMax`, and add an
adjacent `no-mistakes-timeout-reason` comment naming the work that needs it.

## Suppression

Prefer fixing the wait or configuring a justified cap. A reviewed exception
can use the rule-specific directive:

```ts
// no-mistakes-disable-next-line vitest-timeout-cap -- exercises the slow migration path
it("runs the migration", { timeout: 45_000 }, async () => {});
```

`no-mistakes-disable-line` suppresses a finding on that line.
`no-mistakes-disable-file` opts out the whole file when placed before the
first code token. Directives accept either `vitest-timeout-cap` or
`no-mistakes/vitest-timeout-cap`. Standard ESLint/Oxlint disable directives
also apply.

## Delegating unresolved configuration values

`configUnknownValues` defaults to `"inherit"`, preserving `unknownValues` behavior.
Explicit `"defer-to-runner"` delegates only unresolved configuration/project
carriers to a separate effective-runner admission policy. Known invalid and
oversized numeric configuration values still report. This option does not change
case, hook, suite or runtime-setter analysis. Findings outside configuration
retain their current behavior.

This option is a consumer policy decision, not proof that an external guard exists.
Use it only where the normal runner continuously validates effective selected
project budgets, including CLI overrides, before test execution, with required CI
controls that fail when that owner is absent. A clean baseline snapshot, alternate
config bypass, filename exclusion or general unknown-value ignore is not a
substitute. The option does not establish repository-wide timeout closure.
