export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(choose() ? { retries: 1 } : { retries: 2 }),
};
