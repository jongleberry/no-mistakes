# `no-mistakes/playwright-test-timeout-cap`

## Why

Keep test and hook deadlines positive, finite and bounded. This opt-in ESLint/Oxlint
rule owns Playwright test deadlines; `playwright-assertion-timeout-cap` continues
to own assertion waits separately.

## Disallowed

The rule checks admitted `test.setTimeout`, actual test/hook callback TestInfo
setters, `test.info()` setters, `describe.configure` timeout fields, recognized
configuration/project timeout fields and fixture tuple timeout options. It follows
immutable aliases, renamed destructuring, namespace imports, bound setters with
matching receivers and statically known computed names. Repeated
`require("@playwright/test")` loads of the same export are the same receiver. Partially applied setters
or slow methods and dynamic members on a proven framework API report as
unresolved under `unknownValues: "finding"`. Later call arguments do not
replace pre-bound arguments. [Unknown values](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/packages/eslint-plugin-no-mistakes/src/rules/playwright-test-timeout-cap.js#L28-L34) and [bound setters](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/packages/eslint-plugin-no-mistakes/src/rules/playwright-test-timeout-cap.js#L82-L106).

```ts
import { test } from '@playwright/test';
const { setTimeout: deadline } = test;
deadline(0);
test('too slow', async ({}, info) => {
  info.setTimeout(15000);
  info.slow(); // Effective45000 exceeds the default30000 cap.
});
```

## Allowed

The following describes locally legal operations, not full inherited-slot proof.

Positive finite values at or below the cap are accepted when `banOverrides` is
left off. Numeric arithmetic uses
an existing value evaluator, not execution or coercion. False slow conditions are
inert. A proven5000 slot becomes15000 after one slow call; repeated slow calls do
not multiply again. A later setter replaces the slot without resetting the SDK
slow latch. Ordinary fixture payload `{timeout:60000}` is not a fixture deadline;
only the SDK's fixture tuple options carry that budget.

```ts
import { test } from '@playwright/test';
test('bounded', async ({}, info) => {
  info.setTimeout(5000);
  info.slow();
  info.slow(); // Still15000.
});
```

These local setter/slow operations are legal. Under finding policy the test
registration still receives `effectiveSlot`: the preceding inherited deadline and
latch have not been proved by this callback. This is not a clean-file example or
an assertion that the legal slow operations exceed the cap.

## Scope and unresolved evidence

`require("@playwright/test")` and `import pw = require("@playwright/test")` are namespaces of that module, including `const { test: t } = require("@playwright/test")`. A named `import { test } from "@playwright/test"` carries that same module source, so `test.setTimeout.bind(require("@playwright/test").test)(45000)` is that `setTimeout` call. A dynamic `require` is unresolved and follows `unknownValues`, which stays `"ignore"` by default. `test.setTimeout(15000) as void`, a `.bind!` callback, and `export default defineConfig(...) satisfies object` are the inner call. A wrapped `test.slow(false)` stays inert when `banOverrides` is true.

SDK `import { default as test }` has the same builtin identity as a default
import; arbitrary helper defaults do not. Callback `.bind(thisArg)` preserves
parameter positions. Pre-bound arguments or spread binding arguments instead
leave the callback carrier unresolved at the registration. It reports under
`unknownValues: "finding"`. [Bound callback handling](https://github.com/jongleberry/no-mistakes/blob/cc505a7c1e9c3cb6ad6d69cce53633b67d0c999e/packages/eslint-plugin-no-mistakes/src/rules/playwright-test-timeout-cap.js#L99-L106). Immutable aliases
of these callbacks preserve that distinction. Receiver-only bound callbacks retain
locally legal false/short slow behavior, independently of inherited-slot findings.

TypeScript external import-equals declarations resolve as namespaces for the
SDK and configured registration packages. A missing options argument on
`test.extend` or `test.describe.configure` follows `unknownValues`.

The public default import and namespace `.default` identify test only for
`@playwright/test`, never arbitrary helper defaults. Named callbacks, const callback
aliases and function declarations acquire TestInfo only through a collected
registration using that function. Similar parameter names on ordinary functions
do not supply framework provenance. Multiple registration owners do not prove a
single initial slot/latch; inherited effectiveSlot findings remain.

This file-local rule does not resolve imported config values or build a new
cross-file parser/graph. Such carriers produce findings under finding policy, including opaque registrar
arguments to `mergeTests`, unresolved approved helper wrappers and imported
fixture entries whose tuple/options shape is unknown.
Straight-line setters inside a proven test/hook callback establish its local slot
for subsequent slow calls. When an inherited latch is unresolved, multiplication
is only an upper bound: a legal upper bound is accepted, while an over-cap upper
bound produces an unknown finding rather than falsely claiming multiplication; unresolved inherited project/suite slots, conditional
control flow and fixture-callback slow conditions remain unknown. These source
findings do not claim full project/helper registration closure. Prepared upstream
integration facts are required for that separate inventory/closure proof.

Bare registrations do not silently pass inherited-slot uncertainty. Finding
policy emits `effectiveSlot` even when subsequent local setters are bounded;
these do not prove the deadline active before the setter. Unknown methods on an
admitted test owner also produce carrier findings. Known SDK info/step roles are
separate from test-slot setters; this rule does not qualify step deadlines.
Assertion roles retain the separate assertion rule. Ordinary calls may invalidate
local slot/latch knowledge because their effects are not proved.

The current implementation supplies unresolved findings, not cross-file owner
proof. Longer-term closure belongs in existing canonical prepared owner facts,
with fixtures for effective project/suite/helper slots and latch provenance.
There is no unchecked proof option or alternate consumer parser. Factory-wrapped
config outputs remain findings until their actual producer values are resolved;
an opaque finding does not repair an over-cap consumer deadline.

## Related rules

- [`playwright-assertion-timeout-cap`](playwright-assertion-timeout-cap.md) owns assertion waits.
- [`vitest-timeout-cap`](vitest-timeout-cap.md) owns Vitest timeout carriers.

Callable timeout values remain unknown even when their return expression is a
known number. For example, `test.setTimeout(() => 1)` does not establish a
one-millisecond deadline, and a subsequent `test.slow()` retains an unknown
effective deadline. Numeric timeout values retain their normal cap checks.
