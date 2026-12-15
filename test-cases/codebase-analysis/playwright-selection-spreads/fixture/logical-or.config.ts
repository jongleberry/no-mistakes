export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(true || { retries: 1 }),
};
