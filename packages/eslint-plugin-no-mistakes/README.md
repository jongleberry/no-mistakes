# eslint-plugin-no-mistakes

ESLint and Oxlint rules that keep TS/JS, React, Next.js, and Playwright code
static enough for `no-mistakes` analyzers. They exist so agents cannot hide
callers, fetches, or selectors behind aliases and dynamic values. See
[why no-mistakes exists](../../docs/why.md).

```sh
npm install --save-dev eslint-plugin-no-mistakes
```

For `async-call-disposition` to inspect imported callback implementations when
the linter does not provide a TypeScript program (including Oxlint's
`--type-aware` mode), install TypeScript 6. TypeScript 5 also satisfies the
optional peer range (`>=5 <7`).

```sh
npm install --save-dev typescript@6
```

`typescript` and `@typescript-eslint/parser` are optional peers, but only
`typescript` is required for the cross-file proof. When the ESLint parser is
absent, the proof parses supported syntax with `ts.createSourceFile`; unsupported
syntax stays unproven. The fallback needs Bundler module resolution and the
JavaScript compiler API. TypeScript 7 does not expose that API from
`typescript`. With missing or incompatible tooling, calls that rely on this
cross-file proof are reported as unproven. Same-file proofs and explicitly
configured awaiting-consumer contracts continue to work. When ESLint provides a
typed TypeScript program, the rule uses it for the typed proof.

Configure the plugin in a flat config and scope rules with `files` globs. For
example, this checks test files for skipped or exclusive tests while allowing
`todo`:

```js
import noMistakes from "eslint-plugin-no-mistakes";

export default [
  {
    files: ["**/*.test.*", "tests/**"],
    plugins: { "no-mistakes": noMistakes },
    rules: { "no-mistakes/test-no-skips": ["error", { allow: ["todo"] }] },
  },
];
```

See [`test-no-skips`](../../docs/eslint-rules/test-no-skips.md) for the rule's
behavior and configuration, and the [ESLint rule index](../../docs/eslint-rules/README.md)
for the complete list.

To cap long Vitest timeouts, enable `no-mistakes/vitest-timeout-cap` in the
test and Vitest config files selected by your flat-config globs. It defaults to
5,000 ms for configured test and hook timeouts and 30,000 ms for per-test and
hook overrides. Overrides above the default cap require an adjacent
`// no-mistakes-timeout-reason: <specific reason>` comment.
See the [rule documentation](../../docs/eslint-rules/vitest-timeout-cap.md)
for options and examples.

`gh-api-argument-safety` is an opt-in rule for structured endpoint fields and explicit API methods.
See [options and examples](../../docs/eslint-rules/gh-api-argument-safety.md).

`no-localhost-env-fallback` checks configured public origins for loopback defaults.
See [examples](../../docs/eslint-rules/no-localhost-env-fallback.md).

`no-argv-main-guard` is an opt-in rule for symlink-sensitive entrypoint comparisons.
See [options and examples](../../docs/eslint-rules/no-argv-main-guard.md).

`no-locale-less-date-format` is an opt-in rule requiring explicit locale arguments
for formatting methods and configured constructors. Scope it with flat-config
`files`/`ignores`. See the
[options and examples](../../docs/eslint-rules/no-locale-less-date-format.md).

`no-comment-phrases` is an opt-in rule for configured phrases in line and block comments.
See [options and examples](../../docs/eslint-rules/no-comment-phrases.md).

`forbidden-member-chains` is an opt-in rule for configured static member-access chains.
See [options and examples](../../docs/eslint-rules/forbidden-member-chains.md).

`playwright-no-swallowed-visibility` is an opt-in rule for Playwright state checks whose rejection becomes a boolean literal.
See [options and examples](../../docs/eslint-rules/playwright-no-swallowed-visibility.md).

`no-object-mutation` is deprecated with no replacement. Existing opt-in
configurations keep reporting shared object writes and mutating calls.
See [options and examples](../../docs/eslint-rules/no-object-mutation.md).

`postgres-no-async-sql-builder` is an opt-in rule for async SQL builders that never wait.
It suggests removing `async` only when the visible contract allows a synchronous return, and it never autofixes.
See [options and examples](../../docs/eslint-rules/postgres-no-async-sql-builder.md).

`postgres-pool-requires-error-listener` is an opt-in rule for node-postgres pools
without a same-module idle-client error listener. Compatible module names can
be added with `extraModules`.
See [options and examples](../../docs/eslint-rules/postgres-pool-requires-error-listener.md).

`postgres-no-external-call-while-holding-client` is an opt-in rule that rejects
a straight-line awaited call outside Postgres, such as `fetch`, a queue, or
Redis, while a pooled client is still held. A branch, loop, `try`/`finally`,
or helper is skipped. It judges one file: an imported helper stays quiet
unless that helper's module is external or `externalModules` names it. An
awaited helper in `transactionEndHelpers` can end a transaction hold.
See [options and examples](../../docs/eslint-rules/postgres-no-external-call-while-holding-client.md).

`postgres-no-pool-query-while-holding-client` is an opt-in rule that rejects
a straight-line `pool.query` or `pool.connect` while a client from that same
pool is still held. A branch, loop, `try`/`finally`, or helper is skipped.
It judges one file: an imported helper stays quiet unless `checkoutHelpers`
or `poolFactories` names it.
See [options and examples](../../docs/eslint-rules/postgres-no-pool-query-while-holding-client.md).

`require-options-on-imported-call` requires a static options object on configured
imports, globals with no local binding, and terminal methods with a matching receiver shape.
See [options and examples](../../docs/eslint-rules/require-options-on-imported-call.md).

`restricted-api-usage` is an opt-in import/export-name and call-name policy.
See [options and examples](../../docs/eslint-rules/restricted-api-usage.md).

`openai-no-chat-completions` is an opt-in ban on a configured SDK's
`chat.completions` chain. It is not in the recommended or strict presets.
See [options and examples](../../docs/eslint-rules/openai-no-chat-completions.md).

Opt-in client contracts: [`no-consecutive-unbatched-reads`](../../docs/eslint-rules/no-consecutive-unbatched-reads.md) configures adjacent awaited read batching; [`require-top-level-registration`](../../docs/eslint-rules/require-top-level-registration.md) configures owner-module lifecycle registration. Both support ESLint/Oxlint and have no product defaults.

`no-top-level-await` is an opt-in rule for asynchronous module evaluation.
See [options and examples](../../docs/eslint-rules/no-top-level-await.md).

`test-no-nullish-tolerant-assertion` is an opt-in rule for nullish-tolerant
fallbacks, constructed `toBeInstanceOf`, `.resolves.not.toThrow()`, and
same-call assertions.
See [options and examples](../../docs/eslint-rules/test-no-nullish-tolerant-assertion.md).

[`restricted-member-reads`](../../docs/eslint-rules/restricted-member-reads.md) is opt-in. A test can replace a live method safely while reading it can expose the original implementation.

[`restricted-factory-usage`](../../docs/eslint-rules/restricted-factory-usage.md) is opt-in. Ownership concentrates resource creation in one module.

[`restricted-jsx`](../../docs/eslint-rules/restricted-jsx.md) is opt-in. Forbid configured JSX elements or literal attribute values and require props on imported components.

[`no-eager-promise-fanout`](../../docs/eslint-rules/no-eager-promise-fanout.md) is opt-in. An eager iterator starts work before the aggregate waits.

Two opt-in React rules cover form feedback.
[`react-form-locks-fields-while-saving`](../../docs/eslint-rules/react-form-locks-fields-while-saving.md)
flags editable fields during a save.
[`react-result-message-needs-live-region`](../../docs/eslint-rules/react-result-message-needs-live-region.md)
flags conditional results that screen readers may miss.
