# `dependabot-cooldown-policy`

## Why and when

An entry without a cooldown can propose updates on the day they are published.
Enable this rule to apply a consistent waiting period as ecosystems are added.

## What it requires

Each update entry in `.github/dependabot.yml` or `.github/dependabot.yaml`
must set a default cooldown at the configured floor. If both files exist, both
are checked. Explicit SemVer cooldown values use the same floor.

The rule resolves YAML aliases and `<<` merge keys before checking each entry,
including chains of merges and sequences such as `<<: [*primary, *fallback]`.
A merge that cannot be applied, such as a scalar `<<: 7`, is a failed input rather than a dropped key.
Explicit keys take precedence over merged keys. Earlier mappings in a merge
sequence take precedence over later mappings.

## Valid example

With the options above, this entry is compliant. Both day values meet the floor,
the explicit PR limit is valid, and the exclusion matches the allowlist.

```yaml
# .github/dependabot.yml
version: 2
updates:
  - package-ecosystem: npm
    directory: /
    schedule: { interval: weekly }
    open-pull-requests-limit: 3
    cooldown:
      default-days: 7
      semver-major-days: 14
      exclude: ["@example/internal"]
```

## Counterexample

This entry omits the PR limit, sets two day values below seven, and excludes a
package outside the allowlist.

```yaml
# .github/dependabot.yml
version: 2
updates:
  - package-ecosystem: npm
    directory: /
    schedule: { interval: weekly }
    cooldown:
      default-days: 3
      semver-major-days: 0
      exclude: ["external-package"]
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/dependabot-cooldown-policy.md).

## Stale exceptions

An `exemptEcosystems` entry is used when it suppresses a policy finding for that
ecosystem. An update that already meets the cooldown policy leaves its exception
unused. A stale exception is reported as `unused-allow-entry` when every
Dependabot config in scope was checked successfully.
