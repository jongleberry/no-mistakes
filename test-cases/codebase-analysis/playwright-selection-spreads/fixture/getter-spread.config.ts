export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(true ? { get retries() { return 1; } } : null),
};
