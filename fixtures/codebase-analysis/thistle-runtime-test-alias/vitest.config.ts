export default { test: { include: ["meadow.test.ts"], alias: { "@thistle/sprig": "./packages/sprig/src/index.ts" } }, resolve: { alias: { "@other": "./else.ts" } } };
