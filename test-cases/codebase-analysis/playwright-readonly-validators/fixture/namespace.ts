import * as runner from "@playwright/test";
export default runner.defineConfig(
  { projects: [{ testDir: "browser" }] },
  { projects: [{ testDir: "desktop" }] },
);
