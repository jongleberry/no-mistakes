export default {
  projects: [{ testDir: "browser" }],
  ...(process.env["CI"] ? { workers: 1 } : {}),
};
