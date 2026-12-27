export default { resolve: { alias: { "@thistle/sprig": "./packages/sprig/src/index.ts" } }, test: { projects: [
  { extends: false, test: { include: ["meadow.test.ts"] } },
] } };
