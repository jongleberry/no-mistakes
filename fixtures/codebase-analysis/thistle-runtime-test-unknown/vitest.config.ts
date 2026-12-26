import { mergeConfig } from "vitest/config";

export default mergeConfig(
  { test: { include: ["meadow.test.ts"] } },
  { test: { alias: loadMappings() } },
);
