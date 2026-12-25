import { defineConfig, mergeConfig } from "vitest/config";
import { icons } from "./presets/icons";

const shared = defineConfig({ test: { environment: "node" } });
const unit = mergeConfig(shared, {
  test: { name: "unit", include: ["src/**/*.test.ts", "lib/**/*.test.ts"] },
});
const web = mergeConfig(shared, {
  test: { name: "web", include: ["packages/web/**/*.test.ts"] },
});
const api = mergeConfig(shared, {
  test: { name: "api", include: ["packages/api/**/*.test.ts"] },
});

export default defineConfig({ test: { projects: [unit, web, api, icons] } });
