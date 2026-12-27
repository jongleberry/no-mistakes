export default {
  test: { alias: { "@thistle/sprig": "./packages/sprig/src/index.ts" } },
  ...{ test: { include: ["meadow.test.ts"] } },
};
