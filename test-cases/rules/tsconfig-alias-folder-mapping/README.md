# tsconfig-alias-folder-mapping fixtures

`fixture/` is loaded by the rule's Rust unit tests. It covers directory, exact
file, index file, compound-extension, and wildcard-extension targets; real
mapping mismatches; existence checks; multiple roots; and JSONC source locations
through duplicate keys, Unicode escapes, child overrides, and extends arrays.
`resolved-targets/` and `misresolved-targets/` pair right and wrong targets
whose text differs from the repository path: relative, `baseUrl`, inherited,
nested, `${configDir}`, emitted-name (`.js` for `.ts`) and bare-alias forms.
`valid-files/.no-mistakes.yml` also supports CLI and Node API parity checks.
