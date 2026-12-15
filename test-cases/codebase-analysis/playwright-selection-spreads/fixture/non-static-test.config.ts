export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(process.env.CI ? { retries: 1 } : { retries: 2 }),
};
