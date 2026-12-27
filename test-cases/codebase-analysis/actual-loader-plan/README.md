An ordinary require already selects one test. Actual module helpers and
Node loaders must keep their readers in the plan too. A URL base resolves
to src/m.ts even though test/m.ts exists next to the importing test.
The shadowed calls and the unknown base cannot prove a dependency.
