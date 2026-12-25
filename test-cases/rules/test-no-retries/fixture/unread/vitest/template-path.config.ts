import { defineConfig } from "vitest/config";

const root = process.env.APPS_ROOT;

export default defineConfig({
  test: { projects: ["packages/*", `${root}/apps/web`] },
});
