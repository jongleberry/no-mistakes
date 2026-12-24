CommonJS exports in `unique-exports` (#8812).

- `configs`, `migrations` and `handlers` are clean: no checked file reads these
  names, or the value is inline data. `handlers/with-tests.yml` checks the test
  that reads `handler`, so the name is reported.
- `index-files` is clean: each name has one definition.
- `reported` keeps modules that each define the name.
- `readers` reads each name of `src/lib.js` and `src/barrels` in another way.
  `src/twins.mjs` exports every name again, so a name that counts is reported.
  `src/barrels/{spread,assign,assigned-local,filled-local,binding,replaced,wrapped}.js` pass on whole modules,
  `src/holders.js` keeps modules in objects, and `src/whole` stays quiet.
