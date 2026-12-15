export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(true ? { timeout: 1, testDir: "other" } : null),
};
