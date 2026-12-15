import { defineConfig } from "@playwright/test";
const config = { testDir: "browser" };
function* dirs(directory) {
  yield directory;
}
Array.from(dirs(config.testDir));
config.testDir = "desktop";
export default defineConfig(config);
