CommonJS exports in `unique-exports` (#8812).

- `configs`, `migrations` and `handlers` are clean: no checked file reads these
  names, or the value is inline data. `handlers/with-tests.yml` checks the test
  that reads `handler`, so the name is reported.
- `index-files` is clean: each name has one definition.
- `reported` keeps modules that each define the name.
- `readers` reads each name of `src/lib.js` and `src/barrels` in another way.
  `src/twins.mjs` exports each checked name again, so a name that counts is reported.
  `src/barrels/{spread,assign,assigned-local,filled-local,binding,replaced,wrapped}.js` pass on whole modules,
  `src/holders.js` keeps modules in objects, and `src/whole` stays quiet.
- `aliases` reads names through specifiers that do not resolve (#8957). `slugify`,
  `label` and `format` are reported. `register` is read from one of two files, `load`
  and `inspect` come from a package and a built-in module, and no file has the name
  of the module that `up` comes from, so these are clean.
- `loaders` reads names through a `require` that a helper makes. `slugify` and `format`
  are reported. `create` is only passed on, and the `require` of `src/icons` is no
  loader, so these are clean.
- `replaced` exports members of a required object. `parse` and `format` are replaced
  before, so they are reported. `stringify` and `today` are clean.
