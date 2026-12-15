const items = async function* (config) {
  yield config;
};
const cfg = { testDir: "browser" };
for await (const item of items(cfg)) item.testDir = "desktop";
export default cfg;
