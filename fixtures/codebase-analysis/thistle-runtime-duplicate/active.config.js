export default {
  resolve: {
    alias: {
      "@thistle/sprig": "./packages/sprig/src/index.ts",
      "@thistle": "./packages",
      "@thistle/sprig": "./packages/sprig/index.js",
    },
  },
  test: { include: ["meadow.test.ts"] },
};
