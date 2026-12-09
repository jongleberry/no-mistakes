For `unconstructed-error-class`, unresolved constructor targets and otherwise-unused
classes with unresolved constructors or base ancestry produce non-failing
advisories even with `options.unanalyzable: report` (the default).
`advise` also advises; `ignore` omits these diagnostics. Namespace-escape-only
uncertainty keeps the shared policy: `report` fails, `advise` advises, and
`ignore` omits it. Definite unused Error classes remain failures under every
policy. Known constructor targets reuse the prepared resolver, including
path aliases, workspace root/wildcard exports and re-exports, and usable package
declarations, and credit the actual class even outside the rule include.
Immutable constructor aliases and declaration members typed `typeof NamedClass`
retain the concrete class identity. Included ambient module declarations and
tsconfig-visible ambient modules, including `export =` namespaces, can prove a
non-Error base; a bare constructor signature cannot. Unset `types` does not
scan installed packages. A relative `extends` path, including one that omits
its json suffix, resolves the same way as the catalog. Known non-Error
globals are quiet; shadowed names resolve independently.
Typed constant facades follow the immutable initializer through export barrels.
Declarations use the re-exporting package's dependency context. Static imports
and re-exports in `.mts`/`.mjs` select conditional `import` declarations;
`.cts`/`.cjs` select `require`. Ambiguous contexts retain branch-agreement checks.
Non-Error targets are silent; otherwise-unused Error subclasses still fail under
every policy.
Ordinary import/call query results remain unchanged. Suppressions apply at the
construction or class line in both report channels. The rule remains `max`
only; a requested `low` warns and runs `max`.
