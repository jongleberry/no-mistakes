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
pnpm --filter=web exec node scripts/check.mjs
pnpm -F web exec node scripts/check.mjs
pnpm -r exec node scripts/check.mjs
pnpm --recursive exec ./scripts/check.sh
pnpm --filter-prod web exec node scripts/check.mjs
npm -w web exec -- node scripts/check.mjs
npm exec --workspace=web -- node scripts/check.mjs
npm --workspaces exec -- node scripts/check.mjs
pnpm --filter ./apps/web exec bash scripts/check.sh
pnpm --filter ./apps/web build
pnpm -r run test
npm -w web run build
pnpm -w exec node scripts/root.mjs
pnpm exec node scripts/plain.mjs
npm -ws exec -- node scripts/check.mjs
npx --workspace=web node scripts/check.mjs
npx -w web node scripts/check.mjs
npx node scripts/plain.mjs
pnpm -r exec bun run build
pnpm --filter web exec bun --cwd tools run build
pnpm --filter web exec bun run scripts/check.ts
pnpm --filter web exec bun --cwd tools scripts/check.ts
pnpm --filter web exec bun --unknown scripts/check.ts
deno run --import-map map.json scripts/build.ts
deno run --import-map=map.json scripts/inline.ts
