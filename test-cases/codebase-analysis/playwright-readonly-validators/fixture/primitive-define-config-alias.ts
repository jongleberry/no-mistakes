import { defineConfig } from "@playwright/test";
const config = { testDir: "browser" };
const alias = config;
function* dirs(directory) {
  yield directory;
}
Array.from(dirs(config.testDir));
export default defineConfig(alias);
