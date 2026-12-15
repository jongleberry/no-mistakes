const config = { testDir: "browser", metadata: "" };
config.metadata = { config };
function* items(value) {
  yield value;
}
for (const item of items(config.metadata)) item.config.testDir = "desktop";
export default config;
