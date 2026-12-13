function makeOptions() {
  return { testIgnore: "**/*.pw.ts" };
}
export default {
  testMatch: "**/*.pw.ts",
  ...makeOptions(),
  projects: [{ testDir: "desktop" }],
};
