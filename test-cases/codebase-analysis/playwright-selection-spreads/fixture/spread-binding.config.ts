const extra = { retries: 2 };
export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(true ? { retries: 1, ...extra } : null),
};
