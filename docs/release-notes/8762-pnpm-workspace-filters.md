---
section: checks
---

### `pnpm-workspace-filters` preset in `config-path-references`

The `pnpm-workspace-filters` preset of
[`config-path-references`](../rules/config-path-references.md) now reads
`--filter=./x`, `-F ./x`, `--filter-prod ./x`, leading-`...` selectors
(`..../x`, `...^./x`) and selectors in braces, so a folder that does not exist
is reported there too. pnpm matches no project and exits 0 for it. False
findings go away for `./x^...`, `{./x}[ref]`, folder globs such as
`./apps/*-service`, flags that pnpm passes on to a script, and commands that
start in another folder. A selector that cannot be judged, such as
`./apps/${{ matrix.app }}`, gives an advisory and no longer stops the rule. The
[saved example](../../test-cases/rules/config-path-references/pnpm-selectors/.github/workflows/missing.yml)
holds each form.
