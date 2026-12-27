export default {
  test: {
    include: ["*.test.ts"],
    alias: { "@thistle/relay": "./packages/relay/src/index.ts" },
  },
};
