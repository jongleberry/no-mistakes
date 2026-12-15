const playwright = require("@playwright/test");
const config = { testDir: "browser" };
function* dirs(directory) {
  yield directory;
}
Array.from(dirs(config.testDir));
playwright.defineConfig = (value) => {
  value.testDir = "desktop";
  return value;
};
export default playwright.defineConfig(config);
