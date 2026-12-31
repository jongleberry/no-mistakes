import { mergeConfig } from "vite";

export default mergeConfig(
  { server: { port: 4173 } },
  { test: { include: ["src/**/*.test.ts"] } },
);
