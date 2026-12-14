declare function getSharedConfig(): Record<string, unknown>;

export default {
  ...getSharedConfig(),
  testDir: "browser",
};
