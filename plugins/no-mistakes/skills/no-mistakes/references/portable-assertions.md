# Portable shortcuts and async throw assertions

Enable either rule independently in ESLint flat config or Oxlint overrides.
Both presets leave them off. With the plugin registered as `no-mistakes`,
scope keyboard checks to portable specs and omit native-only suites.

```json
{
  "files": ["portable/**/*.spec.ts"],
  "rules": {
    "no-mistakes/playwright-no-meta-chord": ["error", {
      "registrationPackages": ["@playwright/test", "browser-kit"]
    }],
    "no-mistakes/test-no-async-to-throw": ["error", {
      "asyncImports": [{ "source": "tile-kit", "name": "render" }]
    }]
  }
}
```

- `registrationPackages` replaces the default list containing `@playwright/test`.
  A stable `const { keyboard: keys } = page` works too. For a conditional,
  keep both receivers traceable and the key at the same argument position.
  Use modules exporting `test`. Replace the exact `Meta` modifier with
  `ControlOrMeta` in a literal chord. Keep the other modifiers and press options.
- `asyncImports` defaults to an empty list. Match the exact module specifier
  and exported name before aliasing (use `default` for default imports).
  Local async functions need no configuration. For Jest, Vitest or Playwright
  assertions, use `await expect(render()).rejects.toThrow()` for a rejection.
  These checks include Vitest `toThrowError` and `.not.toThrowError` with an
  imported `expect`. Wrappers can pass negative numbers and literal arrays.
  For many exports, `asyncImportPatterns` takes entries with both
  `sourceSpecifierPatterns` and `calleeNamePatterns` (globs or `/regex/`).
  Check calls and spreads inside arguments separately for synchronous throws.
  For success, assert the actual fulfillment value with `resolves`.
- For an intentional exception, put `// no-mistakes-disable-next-line playwright-no-meta-chord`
  above the call or substitute `test-no-async-to-throw`. Use
  `no-mistakes-disable-line` on the call or `no-mistakes-disable-file` at the top.
