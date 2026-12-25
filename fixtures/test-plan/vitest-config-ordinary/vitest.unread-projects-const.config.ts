import { createConfig } from "@acme/vitest-config";
import { defineConfig } from "vitest/config";

const web = createConfig({ environment: "jsdom" });

export default defineConfig({
  test: {
    projects: [web, { test: { name: "lib", include: ["lib/**/*.test.ts"] } }],
  },
});
