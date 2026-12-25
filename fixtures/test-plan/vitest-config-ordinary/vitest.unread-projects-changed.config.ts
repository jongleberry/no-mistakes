import { defineConfig } from "vitest/config";
import { addGenerated } from "@acme/vitest-config";

const include = ["src/**/*.test.ts"];
const unit = { test: { name: "unit", include } };

addGenerated(include);

export default defineConfig({
  test: {
    projects: [
      unit,
      { test: { name: "lib", include: ["lib/**/*.test.ts", "packages/**/*.test.ts"] } },
    ],
  },
});
