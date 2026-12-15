export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(true ? { retries: 1, ...{ timeout: 2 } } && false : undefined),
};
