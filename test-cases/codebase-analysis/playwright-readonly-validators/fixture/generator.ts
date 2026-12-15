function* items(config) {
  yield config;
}
const cfg = { testDir: "browser" };
for (const item of items(cfg)) item.testDir = "desktop";
export default cfg;
