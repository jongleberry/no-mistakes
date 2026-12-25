# tsconfig-alias-folder-mapping fixtures

`fixture/` is loaded by the rule's Rust unit tests. It covers directory, exact
file, index file, compound-extension, and wildcard-extension targets; real
mapping mismatches; existence checks; multiple roots; and JSONC source locations
through duplicate keys, Unicode escapes, child overrides, and extends arrays.
`resolved-targets/` and `misresolved-targets/` pair right and wrong targets
whose text differs from the repository path: relative, `baseUrl`, inherited,
nested, `${configDir}`, emitted-name (`.js` for `.ts`) and bare-alias forms.
`nested-base-dir/` holds nested configs whose `baseDir` was written relative to
the tsconfig or to `baseUrl`, beside configs where the target is wrong or either
can be, and entries in which one mapping stays and another does not;
`configs/nested-base-dir-fixed.yml` is the same tree with the advised values.
`config-dir-extends/` has a wrong target in a base named with `${configDir}`.
`valid-files/.no-mistakes.yml` also supports CLI and Node API parity checks.
