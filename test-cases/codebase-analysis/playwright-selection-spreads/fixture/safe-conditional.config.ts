export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(true ? true && { retries: 1, ...{ timeout: 2 } } : undefined),
};
