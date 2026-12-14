declare function getSharedConfig(): Record<string, unknown>;

export default {
  ...getSharedConfig(),
  testDir: "browser",
  projects: [{ name: "browser", testDir: "browser" }],
};
