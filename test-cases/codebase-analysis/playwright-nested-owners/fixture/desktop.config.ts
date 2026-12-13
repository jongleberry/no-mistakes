export default {
  testMatch: "**/*.pw.ts",
  ...loadOptions(process.env.CI),
  name: "desktop",
  testDir: "tests/desktop",
};
