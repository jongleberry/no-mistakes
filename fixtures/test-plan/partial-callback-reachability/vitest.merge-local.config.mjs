import { mergeConfig } from "vitest/config";
const base = {};
export default () => {
  const config = mergeConfig(base, {
    test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] },
  });
  return config;
};
