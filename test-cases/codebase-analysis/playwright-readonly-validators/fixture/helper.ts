function configure(config, mode) {
  return mode === "ci" ? { ...config, retries: 2 } : config;
}
export default configure({ testDir: "browser" }, "ci");
