# Workflow secret inventory

[`workflow-topology-policy`](../rules/workflow-topology-policy.md) can compare
static GitHub Actions secret references with an explicitly declared inventory.
It checks names only. It never contacts GitHub or reads secret values from the
environment.

## Configure the inventory

`repository` lists secret names that are not environment secrets. That includes
repository secrets, organization secrets, and Dependabot secrets. Do not put
those names under `environments`. `environments` maps literal environment names
to names available in that environment. Secret and environment-name matching is
ASCII case-insensitive. Duplicate names within a scope and duplicate
environment keys after case folding are configuration errors. Names must start
with an ASCII letter or underscore and contain only ASCII letters, digits, or
underscores. A name may be declared at repository and environment scope: for a
job in that environment, the environment declaration shadows the same
repository name.

`secretInventory` omitted or set to `null` disables inventory checking. An
empty object enables a strict empty inventory while retaining the default
`GITHUB_TOKEN` exemption.
`reportUnused` defaults to `false`; turn it on to report declared names that
the complete analysis proves unused.

## Name and environment resolution

A workflow, job, or step reference such as `${{ secrets.DEPLOY_TOKEN }}` is
checked against its scope. Jobs without an environment use repository names.
For a job with a literal environment, that environment's declaration takes
precedence for a same-named secret and a missing environment name falls back to
the repository inventory.

Workflow-level references, including top-level `env`, are checked against
`repository`. A name missing there is undeclared. Whether that map is evaluated
again for each job `environment` is not verified, so the undeclared finding is
kept and the same name is not reported unused from an environment inventory.

Reusable workflow contracts define aliases, not inventory entries. If a caller
maps `DEPLOY_KEY: ${{ secrets.CI_DEPLOY_TOKEN }}`, the caller's source name is
`CI_DEPLOY_TOKEN`; the callee's contract name `DEPLOY_KEY` is not counted as a
repository secret use.

## Incomplete analysis

Incomplete analysis only affects the unused proof. Incomplete findings are
emitted only when `reportUnused` is `true`. With the default
`reportUnused: false`, those inputs do not fail the check by themselves. An
incomplete result never hides a static undeclared `secrets.NAME` reference. A
`workflow_call` reference that is not a contract alias is undeclared when the
name is absent from `repository` and from every environment inventory, including
when `reportUnused` is false. A name present in either inventory is not an
undeclared finding; the missing contract only blocks the unused proof.
`secrets: inherit` can pass those caller secrets. That binding is not a
secret-inventory finding.

- a dynamic secret selector, or the whole `secrets` context. `secrets['NAME']`
  is static. `secrets["NAME"]` is not: GitHub expressions require single
  quotes, and wrapping a string in double quotes throws
- an expression-valued job `environment:`
- `secrets: inherit`, a reusable call that cannot be resolved locally, or a
  reusable call cycle
- a workflow or referenced composite action that cannot be read or parsed
- a non-literal `environment:` whose name is declared only on some environment
  and not in `repository` (that name is not proven used or unused)

A call to `owner/repo/...@ref` with a static `secrets:` mapping is fully known
for undeclared checks. The mapping expressions are checked, and the call itself
is not incomplete. An explicit empty mapping passes no secrets.

A non-literal `environment:` still sees repository names. A name absent from
`repository` and from every configured environment inventory is undeclared.

Known static names are still checked. `reportUnused` findings are withheld
when that proof is unavailable. Declarations also need a unique source location
in the effective config file. Inherited or ambiguous declaration locations
produce incomplete analysis rather than an unused finding at a guessed
location.

Composite actions cannot read the `secrets` context directly, even when that
name appears in the inventory. Inventory declarations do
not make direct composite-action access valid. `uses: ./` is the repository-root
`action.yml` or `action.yaml`. Only composite actions reached through
`uses: ./...` from a workflow, or from an action already reached that way, are
scanned. Actions not reached that way are skipped, including actions used only
by remote callers, actions invoked by a path in a script, and an unreferenced
vendored or fixture `action.yml`.

Bare `if` expressions are scanned only for real job-level and step-level `if:`
keys. An action input named `if` under `with:` is ordinary text.

## CLI and Node API parity

Their check reports contain the standard `RuleFinding` records in `rules`.
The N-API entrypoints and report types do not change.
