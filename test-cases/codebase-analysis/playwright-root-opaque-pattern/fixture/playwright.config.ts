export default {
  testMatch: "**/*.pw.ts",
  ...makeOptions(),
  projects: [{ testDir: "desktop" }],
};
