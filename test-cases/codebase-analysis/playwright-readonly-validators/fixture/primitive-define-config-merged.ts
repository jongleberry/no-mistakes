import { defineConfig } from "@playwright/test";
const config = { testDir: "browser" };
function* dirs(directory) {
  yield directory;
}
Array.from(dirs(config.testDir));
export default defineConfig(config, { testDir: "desktop" });
