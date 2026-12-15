const config = { testDir: "browser", metadata: "" };
function* items(value) {
  yield value;
}
function validate(options) {
  for (const item of items(options.metadata)) item.config.testDir = "desktop";
}
config.metadata = { config };
validate(config);
export default config;
