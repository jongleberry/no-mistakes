export default {
  resolve: { alias: { "@thistle/sprig": "./packages/sprig/src/index.ts" } },
  test: { alias: { "@thistle/sprig": "./packages/sprig/index.js" } },
  ...{ test: { include: ["meadow.test.ts"] } },
};
