# Projects

Projects scope rules, framework analysis, and `tests plan` graph construction.
When `projects` are configured, `tests plan` seeds its graph from each
project's `root`, `include`, and `exclude` (plus runner-discovered tests,
framework roots, explicit inputs, and static import closure) rather than
building a graph over every tracked file in the repository. A non-empty `include`
that matches no files emits a `project-include-empty` warning and keeps the
graph bounded.

```yaml
projects:
  api:
    type: server
    root: backend
    routes: ["api/**/*.mts"]
  web:
    type: nextjs
    root: web
    include: ["app/**/*.tsx"]
    exclude: ["app/generated/**"]
    rewrites:
      - source: /posts/:slug*
        destination: /content/posts/:slug*
```

Supported project types include `server`, `nextjs`, `remix`, `vitejs`,
`library`, `tests`, `rust`, and `cloudflare-workers`.

A `root` is one folder, not a glob. When it contains `*`, `?`, `[`, `]`, `{`, or
`}` and no folder of exactly that name exists, loading the configuration fails:
`root: "apps/*"` is an error, and `root: "apps/[tenant]"` is valid when that
folder exists. Add one project for each folder instead:

```yaml
projects:
  admin:
    root: apps/admin
  shop:
    root: apps/shop
```

`type: remix` infers a project root from `remix.config.*` / Vite+Remix when
`root` is omitted. That root feeds a thin file-based `server routes` index
(`app/routes/users.$id.tsx` → `/users/:id`) and `unique-exports` exemptions
for Remix route-module exports (`loader`, `action`, `clientLoader`,
`clientAction`, `meta`, `links`, `ErrorBoundary`). Remix is not added to
`frontend_apps()`, so Playwright coverage and Next.js fetches stay Next.js App
Router–oriented (`page.tsx` routes). `type: vitejs` still only infers a
project root from `vite.config.*`; it does not build a Vite SPA analyzer.

`type: cloudflare-workers` is a scoping label only: there is no wrangler, KV,
or Durable Object domain analyzer.

Prefer explicit `root`, `include`, `exclude`, `routes`, queue settings, and
`trpc.routers` over repository conventions.

For `type: server` projects, `include` and `exclude` also bound which changed
backend files can trigger `playwright-backend-unreachable` in
[`tests plan playwright`](../cli/tests-plan.md#backend-changes-in-playwright-plans).
When the project declares `routes`, a Playwright plan seeds the server side only
from files matched by those globs or by a backend route glob active in the
planned graph, plus their static import closure. An HTTP backend glob is active
only when backend prefixes activate HTTP edge construction, while a
`route-consistency` backend glob is active independently because route
references still use it. Queue workers, CLI scripts, and other in-scope files
outside that closure are not parsed for the Playwright graph and do not warn.
If a file in the closure cannot be read, warning eligibility falls back to the
project scope because the closure is incomplete. Projects without `routes`, and
non-Playwright runners, keep seeding from the whole project scope; there,
exclude non-browser entrypoints such as CLI scripts (`scripts/**`) or queue
workers (`workers/**`), or narrow `include`, so changes there do not warn.
Patterns match both relative to the project `root` and relative to the
repository root.

`rewrites` belongs to the project that owns the routes. Each rule maps a
browser-facing source path to the destination path used by the application;
the fetch and route analyzers use these declarations to connect those paths.
Keep rewrite globs and parameters static so the relationship remains
deterministic.

Empty `trpc.routers` lists disable tRPC procedure extraction. There is no
hardcoded `src/trpc`. Request `--relationship trpc` to traverse
`trpc-call` / `trpc-procedure` edges; they stay out of unfiltered
`dependencies` and `--relationship all`.

```yaml
projects:
  api:
    type: server
    root: backend
    trpc:
      routers: ["src/trpc/**/*.ts"]
```

## Multiple `nextjs` projects

A repository can register more than one `type: nextjs` project (for example
two Next.js apps sharing a monorepo). `no-mistakes` resolves each into its own
frontend app — its own route root and selector roots — instead of picking
one. App-aware Playwright rules (for example `playwright-coverage`,
`playwright-unique-test-ids`, `playwright-prefer-test-id-locators`, and
`playwright-unique-html-ids`) then need each Playwright project bound to the
app it exercises; see
[Multiple frontend apps](tests.md#multiple-frontend-apps) for the binding
mechanisms and what happens when a binding is missing.

## PostgreSQL scope

Optional `postgres` on a project declares one PostgreSQL scope for every
enabled `postgres-*` rule that lists that project, and for
`effects.postgres.project`. The project's existing `root`, `include`, and
`exclude` already bound which files are scanned. `postgres` adds SQL locations
and executor targets. It does not infer `backend/` or scan the repository by
default.

```yaml
projects:
  db:
    root: backend
    include: [services/**, data-stores/**]
    exclude: ["**/*.test.*"]
    postgres:
      sqlInclude: [data-stores/psql/views/**/*.sql]
      schemaCatalogPath: data-stores/psql/schema-snapshot/no-mistakes-catalog.json
      unanalyzableSql: ignore
      executors:
        importSpecifier: "@data-stores/psql"
        extraExecutorNames: [readPool, writePool]
        factoryNames: [beginTransaction]
        typeNames: [TransactionQuery]
        trustedSqlTags: [{ module: "@data-stores/psql", name: sql }]
```

`schemaCatalogPath` is optional. When set, it supplies a saved schema supplement
for facts that migration SQL leaves unknown. A project may share a path
with SQL-only rules such as `postgres-fk-index` and `postgres-no-offset`.
Remove `schemaCatalogPath` from those rules' own `options` to avoid a
configuration error. If no selected check uses a rule-local catalog path,
the warning explains which checks are inactive.

Request a live supplement with `check --connection-env <NAME>`. Shape and
naming checks use proven migration values under every conflict treatment.
See
[optional schema supplements](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).
Regenerate an incompatible catalog with `postgres catalog` rather than editing
its format by hand. A project with migration SQL can run the PostgreSQL
query, predicate, index, and ordering rules with the catalog path omitted.
Checks that need observed index state skip that work and warn.
[Migration-backed checks](../postgres-facts/generated-schema-catalogs.md#migration-backed-query-and-index-checks)

`sqlInclude` and `schemaCatalogPath` are project-root-relative, same as
`include`. Config load prefixes `root` when it copies them onto a rule, because
rule `options.sqlInclude`, `options.include`, and `schemaCatalogPath` are
repository-relative. `importSpecifier` and `unanalyzableSql` are not paths.
Project-level `postgres.unanalyzableSql` retains its existing SQL-specific
name and inheritance behavior for PostgreSQL rules. Config load accepts
`report`, `advise`, `ignore`, and the legacy `fail` and empty string values.
It checks policy names case-insensitively and ignores surrounding whitespace. The
shared `unanalyzable` policy (`report`, `advise`, `ignore`, or `error`) is configured at
the repository or rule-application level; it is separate from this legacy
project setting.
Set `options.unanalyzable: error` on a project-scoped rule to require complete
evidence from opaque migrations for that rule. See
[PostgreSQL schema replay](README.md#postgresql-schema-replay).
An explicit project `report` takes precedence over repository-level defaults for
rules that use the inherited SQL policy.
For [`postgres-grouping-not-aggregation`](../../rules/postgres-grouping-not-aggregation.md),
project `report` and `fail` map to `advise`, matching shared `report` and rule-level
legacy `fail`. The rule only suggests query rewrites and always emits
non-failing advisories. Project `ignore` suppresses only SQL diagnostic advice;
proven grouping advisories remain. A rule's canonical `options.unanalyzable`
can override the inherited policy; restating the legacy project key on the rule
is still a configuration error.
[`postgres-lock-inventory`](../../rules/postgres-lock-inventory.md#options-and-defaults) does not
inherit uncertainty policies: by default (`baselineUnanalyzed: false`) every
inventory gap produces a finding. With `baselineUnanalyzed: true`, unresolved
growth, unused fingerprinted allowances (`stale-baseline`), and whole-file scan
failures produce findings. Legacy line-keyed and per-file entries remain
readable until rewritten. This rule can
use an empty project import specifier with explicit `executorNames: []` for
SQL-only inventory, or with configured helper names for helper-only inventory.
Every key is optional. Other embedded-SQL rules still need a non-empty
`executors.importSpecifier` on the project; an empty specifier does not select
every `.query` call. `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `factoryNames`, and `typeNames` are
copied. A receiver type imported from the configured module but missing from
`postgres.executors.typeNames` is diagnosed by the consuming rule's shared
`unanalyzable` policy. Add the missing imported type name to that project list;
the diagnostic does not automatically select or evaluate its calls.
`postgres.executors.executorNames` replaces the default `[query, read, write]`
list. `postgres.executors.extraExecutorNames` extends that list; the example
above selects all three defaults plus `readPool` and `writePool`.
`postgres.executors.excludeExecutorNames` removes names after that selection
and acknowledges intentionally omitted defaults. Exclusions that are not default
names, or whose defaults are never imported from the selected module and called
in scoped files, produce unused-entry configuration warnings. Setting both
`executorNames` and `extraExecutorNames` is a configuration error. With
`importSpecifier` set, omitting both selection options
retains the defaults. If a replacement omits a default imported from that
module and called in the scoped files, `check` warns with the project or rule,
omitted name, example call site, and fix. See
[executor selection](rules.md#postgresql-executor-selection). Effects do
not gain `functions` or `targets` from that default.

`postgres-no-test-state-mutation` additionally requires rule-local
`options.testGlobs` and accepts `options.helperRoots` to select explicit test
and helper files. The project's scope still bounds those globs. This rule does
not scan project `postgres.sqlInclude` files: only configured executor-reaching
SQL in the selected TS/JS files is checked.

On config load, each enabled `postgres-*` rule whose `projects` list references
at least one project with a `postgres` block inherits that block:

- Two referenced `postgres` blocks must agree on `importSpecifier`, factory
  names, executor names, extras, and exclusions, type names, trusted tags, `schemaCatalogPath`, `unanalyzableSql`, and
  `sqlInclude`. Disagreeing blocks are a config error. A rule cannot mix a `postgres` project
  with a project that has no `postgres` block.
- These rule option keys are a config error even when the value matches the
  project: `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`,
  `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`,
  `unanalyzableSql`, and `sqlIncludeLocked`. `scope: repository` is also an
  error, because repository scope is a second, wider pass.
- Absent keys are filled from the project: `importSpecifier`, `executorNames`,
  `extraExecutorNames`, `excludeExecutorNames`,
  `executorFactoryNames` from `factoryNames`, `executorTypeNames` from
  `typeNames`, `trustedSqlTags`, `schemaCatalogPath`, `unanalyzableSql`, and
  `sqlInclude`. The `postgres-no-duplicate-keyed-lookups` rule inherits the
  project catalog only when its `options` include `views`.

`include`, `exclude`, `options.include`, `options.exclude`, and
`options.sqlInclude` may only narrow. Excludes are added and are not checked.
An empty rule `sqlInclude` means "use the project list", including when the
project omits `sqlInclude`. A non-empty rule `sqlInclude` against an empty
project list is a widen and a config error. Any other non-empty rule pattern is
allowed only when it is proven narrower: it equals a project pattern, or the
project pattern ends in `/**` and the rule pattern starts with that directory
and contains no `..`. `migrations/**/*.sql` does not end in `/**`, so only an
equal pattern is proven against it. An unproven glob is a config error, not a
wider scan. Rule `include` is proven against the project-root-relative
`include`, and the repository-relative form (`root` plus the pattern) must stay
inside the project root. `options.include` and `options.sqlInclude` are compared
after `root` is prefixed onto the project patterns.

`root` names a folder, not a glob. When `options.include`, `options.exclude`, or
`options.sqlInclude` starts with a referenced project's `root` exactly as the
project spells it, that part is the same folder: with `root: apps/[tenant]`,
write `apps/[tenant]/sql/v1/**`. The rest of the pattern is a glob. The escaped
spelling `apps/[[]tenant[]]/sql/v1/**` means the same.

A locked empty `sqlInclude` stays empty for rules that would otherwise replace
an empty list with `**/*.sql`. Rules that do not reference a `postgres` project
keep today's defaults, including per-rule `importSpecifier`. `sqlIncludeLocked`
is internal. Do not set it.

## Generated auto-imports

List declaration files relative to each project root. The default is empty.

```yaml
projects:
  web:
    root: apps/web
    autoImportDeclarations: [.nuxt/imports.d.ts, .nuxt/components.d.ts]
```

Run `pnpm exec nuxt prepare` before analysis for Nuxt 3 or 4. For
`unplugin-auto-import` and `unplugin-vue-components`, run the build that writes
the declarations and list `[auto-imports.d.ts, components.d.ts]` instead.
Keep generated directories ignored. Only the listed declarations and their
local declaration references are read. Regenerate stale or missing files
before relying on negative results.

Named re-exports and typed imports map unbound script names to source exports.
Vue tags match PascalCase and kebab-case. A Lazy name needs its own entry.
Local variables, parameters and explicit imports take precedence.

Paths must stay inside the repository. An outside path is a configuration
error (exit 2). Missing or invalid declarations, missing source targets, and
framework projects whose root cannot be inferred (set `projects.<name>.root` to resolve)
produce `auto-import-declaration` warnings. Check `warnings` in test plans
and impacted checks, including Node results. Inspect `diagnostics` in `dependents`
and `dependencies`. For `dead-exports`, check `partial` and `incompleteFiles`
before removing an export. Regenerate the named declaration and rerun the
query. Valid entries still contribute edges when another declaration fails.
