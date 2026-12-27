import { mergeConfig } from "vitest/config";

export default mergeConfig(
  {
    test: { include: ["meadow.test.ts"] },
    resolve: { alias: { "@thistle/sprig": "./packages/sprig/index.js" } },
  },
  { resolve: { alias: { "@thistle/sprig": "./packages/sprig/src/index.ts" } } },
);
