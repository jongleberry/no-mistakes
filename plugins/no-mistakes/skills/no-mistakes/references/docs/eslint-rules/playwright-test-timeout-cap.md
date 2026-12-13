# `no-mistakes/playwright-test-timeout-cap`

## Options

- `max`: positive finite test/suite/project/runtime cap, default30000.
- `fixtureMax`: separate positive finite fixture cap, defaults to `max`.
- `unknownValues`: `"ignore"` by default; `"finding"` reports unresolved admitted
  values, config/project/fixture carriers and effective slow slots/conditions.
  It also reports `effectiveSlot` at each admitted test, chained or hook
  registration whose inherited configured deadline/latch lacks owner proof.
- `registrationPackages`: explicitly approved module names exporting Playwright
  `test`, `mergeTests` or `defineConfig`; defaults to only `@playwright/test`.
  This is an admission boundary, not proof of an external helper's implementation.
  Unknown wrapper exports from an admitted module produce unresolved findings.
- `exportRoles`: module-specifier-to-export-name maps with roles `"assertion"`,
  `"ordinary"` or `"opaque"`. For example, after inspecting a helper that re-exports
  SDK expect, `{ "../../helpers/test.mts": { "expect": "assertion" } }` keeps its
  assertion calls outside deadline-registrar classification. Repeat for actual
  literal import spellings. Unclassified helper exports remain opaque. This is
  explicitly reviewed producer provenance, not automatic export resolution.
  Never label an unresolved registrar ordinary to waive a finding. Nonempty maps
  for `@playwright/test` are rejected; `test`, `defineConfig` and `mergeTests` roles
  cannot be overridden in any module. Known SDK/registrar identity is immutable.
- `configFiles`: exact filenames or path suffixes whose plain default export is
  a Playwright config root. An unrelated default-export object is not a config.
- `banOverrides`: `false` by default. `true` reports every admitted test deadline
  override, including a positive finite value within `max`. The numeric cap still
  runs, so an over-cap override reports both this ban and the cap finding.
  `test.setTimeout`, `info.setTimeout`, and their renamed destructuring report.
  A member reference that is not called, such as `const remember = test.setTimeout`
  or `const savedTimeout = info.setTimeout`, reports as an escaping reference.
  `info.slow` taken as a value, and `setTimeout` destructured from test info,
  report the same way. `test.slow()` is an override because a true or unknown
  condition triples the deadline; a statically false condition stays inert and
  does not report. `test.slow` taken as a value reports the same way as an
  escaping `setTimeout` reference. `describe.configure({ timeout })` is an
  override. Playwright test details (`test(title, details, body)`, including
  `describe` and `only` / `skip` / `fixme` / `fail`) accept `tag`, `annotation`,
  and `lock` only. Hooks (`beforeAll`, `beforeEach`, `afterAll`, `afterEach`)
  accept a title and a function. A `timeout` property on those calls has no
  effect and reports `noEffect`, which points at `test.setTimeout` or the
  project configuration timeout. `test.configure({ timeout })` produces no
  override finding. It reports as an unrecognized framework API call under
  `unknownValues: "finding"`. This ban does not cover
  `expect(..., { timeout })` (owned by
  [`playwright-assertion-timeout-cap`](playwright-assertion-timeout-cap.md)),
  `page.waitFor*` timeouts, or `test.step` timeouts. Project configuration
  (`defineConfig`, `playwright.config.ts`, and `configFiles`) keeps its timeout
  fields and still follows only the numeric cap. Fixture tuple budgets stay on
  `fixtureMax` and are not this ban. With the option omitted or `false`, every
  form above keeps today's cap behavior: an under-cap override is accepted, and
  an over-cap override still reports. A details or hook `timeout` stays silent
  when the ban is off, because it does not change the deadline.

```ts
import { defineConfig, test } from '@playwright/test';
export default defineConfig({ timeout: 10_000 }); // Project default stays legal.
test.setTimeout(10_000); // Reports only when banOverrides is true.
const remember = test.setTimeout; // Escaping reference reports with the ban.
test.slow(); // Deadline change; reports with the ban.
test.slow(false); // Static false stays inert.
test('widget loads', { timeout: 5_000 }, async () => {}); // Details timeout has no effect.
test.beforeEach({ timeout: 5_000 }, async () => {}); // Hook timeout has no effect.
test.describe.configure({ timeout: 5_000 }); // Suite override; reports with the ban.
test.configure({ timeout: 5_000 }); // Reports with unknownValues: "finding".
test('items stay on the project deadline', async () => {}); // No override.
```

Known later object fields overwrite earlier fields. Unknown spreads preserve
uncertainty unless a relevant field is explicitly replaced later. Config timeout
absence is not itself an invalid or disabled deadline.

## Fix

Use explicit bounded deadlines and synchronization signals. When `banOverrides`
is on, delete the per-test override instead of picking a smaller number; leave
the deadline in project configuration. A `timeout` on test details or a hook
does not set a deadline; remove it and use `test.setTimeout` or the project
configuration timeout. Keep imported/helper
ownership explicit and unknown admitted carriers visible until their owning
prepared config facts can resolve them. Do not replace uncertainty with a larger
cap or automatically reject a proven legal short slow slot.

## Suppression

The normal `no-mistakes-disable-file`, `no-mistakes-disable-line` and
`no-mistakes-disable-next-line` directives apply with this rule name. Suppressions
are deliberate source scope, not a substitute for resolving unintended opacity.

```ts
import { test } from '@playwright/test';
// no-mistakes-disable-next-line playwright-test-timeout-cap -- intentional unresolved owner fixture
test('owner proof example', async () => {});
```

## Fixture tuple positions

Fixture tuples follow Playwright's runtime predicate: an array whose actual
second slot is an object. Extra tail elements do not hide timeout options, and
array holes retain their runtime positions. A spread with unknown length before
that slot remains an unknown carrier; an unknown tail after a proved second slot
does not move its options. Mutated array identities lose their positional proof.

Proved primitive or function second slots are ordinary fixture data, including a
function whose projected return value is an object. Null and unresolved
object-like options remain findings under `unknownValues: "finding"`; this rule
does not claim that an SDK-invalid null options value is a valid fixture.

## Delegating unresolved configuration values

`configUnknownValues` defaults to `"inherit"`, preserving `unknownValues` behavior.
Explicit `"defer-to-runner"` delegates only unresolved configuration/project
carriers to a separate effective-runner admission policy. Known invalid and
oversized numeric configuration values still report. This option does not change
case, hook, fixture, registration, suite or runtime-setter analysis; inherited
Playwright slot findings remain findings.

This option is a consumer policy decision, not proof that an external guard exists.
Use it only where the normal runner continuously validates effective selected
project budgets, including CLI overrides, before test execution, with required CI
controls that fail when that owner is absent. A clean baseline snapshot, alternate
config bypass, filename exclusion or general unknown-value ignore is not a
substitute. The option does not establish repository-wide timeout closure.
