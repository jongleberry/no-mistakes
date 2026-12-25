---
section: checks
---

### Playwright selector rules resolve prop defaults by symbol

[Playwright coverage](../rules/playwright-coverage.md),
[unique test ids](../rules/playwright-unique-test-ids.md), and
[unique HTML ids](../rules/playwright-unique-html-ids.md) now match prop
defaults by `oxc_semantic` symbol instead of text scanning.

Prop defaults that the previous text scanner falsely treated as shadowed
(for example `const { open } = useMenu({ id })` inside
`function Row({ id = "row" })`) are now read as sure values, including at
`effort: low`. Those rules can start reporting newly read defaults,
`playwright check` (including `--assert-unique-test-ids` and
`--assert-unique-html-ids`) can list more repeats in `duplicateSelectors`
or exit 1, and
[`playwright-prefer-test-id-locators`](../rules/playwright-prefer-test-id-locators.md)
can change where `app_text` uses the same prop-default lookup (`role`,
`type`, `alt`, selector refs).

Conversely, a callback parameter that genuinely shadows a prop default
(`ids.map((id) => <li data-testid={id} />)`) or a member write through
`satisfies`, `<T>`, or wrapped `Object.assign` is no longer read as a sure
value. An existing `baselineRatchet` entry targeting such a value (for
example `data-testid=row`) can become stale and cause `baselineRatchet` to
exit 1.
