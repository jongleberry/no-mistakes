import { defineConfig, defineProject } from "vitest/config";

export default defineConfig({
  test: {
    retry: 0,
    projects: [defineProject(({ mode }) => ({ test: { name: "unit", retry: 3 } }))],
  },
});
