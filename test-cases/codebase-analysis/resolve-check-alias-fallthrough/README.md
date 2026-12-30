# `resolve-check` where an alias has no file

`fixture/tsconfig.json` maps every name with `"*"`. TypeScript tries the alias first and
then goes on to `node_modules`, so an alias without a file does not make an import wrong.

| File | Holds |
| --- | --- |
| `src/correct.ts` | Imports that exist: packages, a workspace package, builtins, one file behind the alias |
| `src/unjudged.ts` | Only the private paint-kit subpath is excluded by exports. The remaining imports cannot be judged. |
| `src/missing.ts` | Imports that do not exist, also inside an installed package |
| `src/shape-types.ts` | Declaration files imported without `type` and used only as types |
| `src/shape-values.ts` | The same declaration file, used as a value, re-exported and loaded for its effects |
| `src/ambient.d.ts` | A declaration file that imports another one |

- `paint-kit` has `exports`, which names `brushes` and `tools/*`. It hides `lib/mixer.js`,
  which only `moduleResolution: node` still reads.
- `star-kit` has wildcard `exports`. `"./*"` offers any name, but only `lib/here.js` and
  `lib/typed.d.ts` are there. `"./raw/*"` names a file without its extension, which
  TypeScript does not add. `"./list/*"` has an array, which is not read.
- `plain-kit` has no `exports`.
- `brush-set` has only its `@types` package.
- `broken-kit` has a `package.json` that is not JSON, so its paths cannot be judged.
- `mapped-kit` has its path only in `typesVersions`, which depends on the TypeScript version.
- `unpacked-kit` is in `package.json` and is not installed.
- `legacy-kit` is installed without types. `src/shims/legacy-kit.d.ts` declares them.
