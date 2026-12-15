export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(true ? { retries() { return 1; } } : null),
};
