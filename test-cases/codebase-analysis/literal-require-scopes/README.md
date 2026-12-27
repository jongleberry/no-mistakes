# Literal `require()` in every scope

Each file in `fixture/src` loads `price.js`, `tax.json` or `@store/money` through one
form of `require()`. Its name says which. `top-level.js`, `called.js` and
`exported-function.ts` are loads that the call graph proves. A caller in another file
or a test runner decides about the rest. `created-require.mjs` uses a
known Node loader base. `require-*`, `module-require.js` and `computed.js` are not literal calls of the module loader.
