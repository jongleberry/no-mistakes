import { defineConfig } from "vitest/config";
import { workersPlugin } from "./workers-plugin";

export default defineConfig({
  plugins: [workersPlugin],
  test: {
    include: ["test/**/*.test.ts"],
  },
});
