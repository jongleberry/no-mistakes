pnpm --filter tools exec node scripts/check.mjs
pnpm -C./ exec node scripts/build.mjs
pnpm -Capps/tools exec node scripts/local.mjs
pnpm --prefix=./ exec node scripts/root.mjs
pnpm --silent
pnpm --silent exec node scripts/silent.mjs
pnpm --dir
bun test --timeout 100 scripts/unit.test.ts
bun lint --fix scripts/lint.ts
bun fmt --check scripts/format.ts
bun build --outdir out scripts/entry.ts
bun test --coverage
