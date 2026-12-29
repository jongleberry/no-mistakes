# Node scripts launched from a module directory

Run `node run.test.mts`, `node nested.test.cjs` and `node exported.mts` from
`fixture/`. Each script prints its name. The cases cover an ES module's local
`__dirname`, constants declared below their launchers and shadowed bindings.
The final `true` in the first case means Node could not load `missing.mts`
even though a TypeScript alias points to a real file. The graph must leave
out that alias and the launch report must show `./missing.mts` as unknown.
