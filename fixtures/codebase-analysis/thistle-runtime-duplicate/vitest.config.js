export default {
  resolve: {
    alias: {
      "@thistle/sprig": "./packages/sprig/index.js",
      "@thistle": "./packages",
      "@thistle/sprig": "./packages/sprig/src/index.ts",
    },
  },
  test: { include: ["meadow.test.ts"] },
};
